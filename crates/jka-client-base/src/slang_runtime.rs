//! In-process, pinned Slang compiler for generated Vulkan and DX12 stages.
//! Never consult PATH, the game/mod search paths, or launch an executable.
use std::collections::BTreeMap;

mod modules;
pub use modules::{module_digest, compile_validated};

// SlangStage values from the same pinned slang.h as the fragment route.
#[derive(Clone, Copy)]
pub enum Stage { Vertex = 1, Fragment = 5, Compute = 6 }

pub fn compile_fragment(
    source: &str, entry: &str, defines: &BTreeMap<String, String>,
    flags: &[&str], profile: &str, version: &str,
) -> Result<Vec<u8>, String> {
    compile_stage(source, entry, Stage::Fragment, defines, flags, profile, version)
}

pub use native::compile_stage;
#[cfg(windows)]
pub use native::compile_hlsl;

mod native {
    use super::{BTreeMap, Stage};
    use std::{
        ffi::{c_char, c_void, CStr, CString},
        path::Path,
        ptr::null,
        sync::{Condvar, Mutex, MutexGuard, OnceLock},
        time::{Duration, Instant},
    };

    // Client-owned runtime files under DinurdoJK/dependencies, per platform.
    // The Unix names are the ones in the official Slang release archives.
    #[cfg(windows)]
    const COMPILER_LIBRARY: &str = "slang-compiler.dll";
    #[cfg(windows)]
    const OPTIMIZER_LIBRARY: &str = "slang-glslang.dll";
    #[cfg(target_os = "macos")]
    const COMPILER_LIBRARY: &str = "libslang-compiler.dylib";
    #[cfg(target_os = "macos")]
    const OPTIMIZER_LIBRARY: &str = "libslang-glslang-2026.8.dylib";
    #[cfg(all(unix, not(target_os = "macos")))]
    const COMPILER_LIBRARY: &str = "libslang-compiler.so";
    #[cfg(all(unix, not(target_os = "macos")))]
    const OPTIMIZER_LIBRARY: &str = "libslang-glslang-2026.8.so";

    // These are the official C exports from the pinned v2026.8 slang.h and
    // slang-deprecated.h, not handwritten C++ object layouts. Keep the small
    // compatibility surface version-pinned; it is deprecated upstream.
    type Handle = *mut c_void;
    type ResultCode = i32;
    const SOURCE_SLANG: i32 = 1;
    const TARGET_SPIRV: i32 = 6;
    #[cfg(windows)]
    const TARGET_HLSL: i32 = 5;
    const PASS_THROUGH_SPIRV_OPT: i32 = 11;

    #[cfg(windows)]
    struct Dll(windows_sys::Win32::Foundation::HMODULE);
    #[cfg(windows)]
    impl Dll {
        fn load(path: &Path) -> Result<Self, String> {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::System::LibraryLoader::{
                LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            };
            if !path.is_absolute() || !path.is_file() {
                return Err(format!("missing Slang runtime: {}", path.display()));
            }
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // Resolve imports only beside the selected DLL or in System32.
            let module = unsafe {
                LoadLibraryExW(
                    wide.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            };
            if module.is_null() {
                return Err(format!(
                    "load {}: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                ));
            }
            Ok(Self(module))
        }

        /// NUL-terminated export name.
        fn symbol(&self, name: &str) -> Option<*const c_void> {
            use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
            unsafe { GetProcAddress(self.0, name.as_ptr()) }.map(|address| address as *const c_void)
        }
    }
    #[cfg(windows)]
    impl Drop for Dll {
        fn drop(&mut self) {
            unsafe {
                windows_sys::Win32::Foundation::FreeLibrary(self.0);
            }
        }
    }

    #[cfg(unix)]
    struct Dll(libloading::os::unix::Library);
    #[cfg(unix)]
    impl Dll {
        fn load(path: &Path) -> Result<Self, String> {
            use libloading::os::unix::{Library, RTLD_LOCAL, RTLD_NOW};
            if !path.is_absolute() || !path.is_file() {
                return Err(format!("missing Slang runtime: {}", path.display()));
            }
            // An absolute path: the system library search is never consulted.
            unsafe { Library::open(Some(path), RTLD_NOW | RTLD_LOCAL) }
                .map(Self)
                .map_err(|error| format!("load {}: {error}", path.display()))
        }

        /// NUL-terminated export name.
        fn symbol(&self, name: &str) -> Option<*const c_void> {
            unsafe { self.0.get::<*const c_void>(name.as_bytes()) }
                .ok()
                .map(|symbol| *symbol)
                .filter(|address| !address.is_null())
        }
    }

    struct Api {
        version: unsafe extern "C" fn() -> *const c_char,
        create_session: unsafe extern "C" fn(*const c_char) -> Handle,
        destroy_session: unsafe extern "C" fn(Handle),
        create_request: unsafe extern "C" fn(Handle) -> Handle,
        destroy_request: unsafe extern "C" fn(Handle),
        add_target: unsafe extern "C" fn(Handle, i32) -> i32,
        find_profile: unsafe extern "C" fn(Handle, *const c_char) -> u32,
        set_target_profile: unsafe extern "C" fn(Handle, i32, u32),
        options: unsafe extern "C" fn(Handle, *const *const c_char, i32) -> ResultCode,
        add_unit: unsafe extern "C" fn(Handle, i32, *const c_char) -> i32,
        add_source: unsafe extern "C" fn(Handle, i32, *const c_char, *const c_char),
        add_entry: unsafe extern "C" fn(Handle, i32, *const c_char, u32) -> i32,
        check_optimizer: unsafe extern "C" fn(Handle, i32) -> ResultCode,
        compile: unsafe extern "C" fn(Handle) -> ResultCode,
        diagnostics: unsafe extern "C" fn(Handle) -> *const c_char,
        code: unsafe extern "C" fn(Handle, i32, *mut usize) -> *const c_void,
        container: unsafe extern "C" fn(Handle, *mut usize) -> *const c_void,
        add_library: unsafe extern "C" fn(Handle, *const c_char, *const c_void, usize) -> ResultCode,
    }
    impl Api {
        fn load(dll: &Dll) -> Result<Self, String> {
            macro_rules! symbol {
                ($name:literal) => {{
                    let address = dll.symbol(concat!($name, "\0")).ok_or_else(|| {
                        concat!("Slang library missing export ", $name).to_owned()
                    })?;
                    // Exact signatures are declared above from the pinned headers.
                    unsafe { std::mem::transmute(address) }
                }};
            }
            Ok(Self {
                version: symbol!("spGetBuildTagString"),
                create_session: symbol!("spCreateSession"),
                destroy_session: symbol!("spDestroySession"),
                create_request: symbol!("spCreateCompileRequest"),
                destroy_request: symbol!("spDestroyCompileRequest"),
                add_target: symbol!("spAddCodeGenTarget"),
                find_profile: symbol!("spFindProfile"),
                set_target_profile: symbol!("spSetTargetProfile"),
                options: symbol!("spProcessCommandLineArguments"),
                add_unit: symbol!("spAddTranslationUnit"),
                add_source: symbol!("spAddTranslationUnitSourceString"),
                add_entry: symbol!("spAddEntryPoint"),
                check_optimizer: symbol!("spSessionCheckPassThroughSupport"),
                compile: symbol!("spCompile"),
                diagnostics: symbol!("spGetDiagnosticOutput"),
                code: symbol!("spGetEntryPointCode"),
                container: symbol!("spGetCompileRequestCode"),
                add_library: symbol!("spAddLibraryReference"),
            })
        }
    }

    pub(super) enum Input<'a> { Direct, Serialize, Link(&'a [u8]) }

    struct Session {
        api: Api,
        handle: Handle,
        optimizer_path: CString,
        // Keep the loaded DLLs alive for all requests and the session.
        _compiler: Dll,
        _optimizer: Dll,
    }
    // Slang documents that a global session may be shared between threads
    // with external synchronization. A pool lease gives one thread exclusive
    // use of a session for request creation, compilation, and destruction.
    unsafe impl Send for Session {}
    impl Drop for Session {
        fn drop(&mut self) {
            unsafe {
                (self.api.destroy_session)(self.handle);
            }
        }
    }
    impl Session {
        fn load(version: &str) -> Result<Self, String> {
            let compiler_path = crate::dependency_dll::path(COMPILER_LIBRARY)?;
            let optimizer_path = crate::dependency_dll::path(OPTIMIZER_LIBRARY)?;
            // Slang's downstream loader builds the file name itself. Windows
            // takes the path without its extension. Unix takes the directory,
            // where it looks for the versioned libslang-glslang name.
            let optimizer_location = if cfg!(windows) {
                optimizer_path.with_extension("")
            } else {
                optimizer_path.parent().ok_or("Slang optimizer has no directory")?.to_owned()
            };
            let optimizer_arg = CString::new(
                optimizer_location
                    .to_str()
                    .ok_or("Slang optimizer path is not valid UTF-8")?,
            )
            .map_err(|_| "invalid Slang optimizer path")?;
            let compiler = Dll::load(&compiler_path)?;
            let api = Api::load(&compiler)?;
            let tag = unsafe { (api.version)() };
            if tag.is_null() {
                return Err("Slang DLL did not report a version".into());
            }
            let tag = unsafe { CStr::from_ptr(tag) }.to_string_lossy();
            if tag.trim().trim_start_matches('v') != version {
                return Err(format!(
                    "native BSP requires Slang {version}; DLL reports {tag}"
                ));
            }
            // Preload by absolute path and also configure Slang's own downstream
            // lookup below. Do not silently accept missing optimizer support.
            let optimizer = Dll::load(&optimizer_path)?;
            let handle = unsafe { (api.create_session)(null()) };
            if handle.is_null() {
                return Err("could not initialize Slang global session".into());
            }
            Ok(Self {
                api,
                handle,
                optimizer_path: optimizer_arg,
                _compiler: compiler,
                _optimizer: optimizer,
            })
        }

        fn compile_stage(
            &mut self,
            source: &str,
            entry: &str,
            stage: Stage,
            defines: &BTreeMap<String, String>,
            flags: &[&str],
            profile: &str,
            target_format: i32,
            input: Input<'_>,
        ) -> Result<Vec<u8>, String> {
            let source = CString::new(source).map_err(|_| "NUL in Slang source")?;
            let entry = CString::new(entry).map_err(|_| "NUL in Slang entry")?;
            let profile = CString::new(profile).map_err(|_| "NUL in Slang profile")?;
            let profile = unsafe { (self.api.find_profile)(self.handle, profile.as_ptr()) };
            if profile == 0 {
                return Err("Slang did not recognize the target profile".into());
            }
            let mut args: Vec<CString> = flags
                .iter()
                .map(|flag| CString::new(*flag))
                .collect::<Result<_, _>>()
                .map_err(|_| "NUL in Slang flag")?;
            if target_format == TARGET_SPIRV {
                for flag in ["-glslang-path", "-spirv-opt-path"] {
                    args.push(CString::new(flag).unwrap());
                    args.push(self.optimizer_path.clone());
                }
            }
            if matches!(input, Input::Serialize) {
                // In API mode -o selects container format. Slang returns the bytes
                // via spGetCompileRequestCode without writing the nominal file.
                args.push(c"-o".to_owned());
                args.push(c"djk.slang-module".to_owned());
            }
            for (name, value) in defines {
                args.push(c"-D".to_owned());
                args.push(
                    CString::new(format!("{name}={value}")).map_err(|_| "NUL in Slang define")?,
                );
            }
            let argv: Vec<_> = args.iter().map(|arg| arg.as_ptr()).collect();
            let argc = i32::try_from(argv.len()).map_err(|_| "too many Slang arguments")?;
            let handle = unsafe { (self.api.create_request)(self.handle) };
            if handle.is_null() {
                return Err("could not create Slang compile request".into());
            }
            let request = Request {
                api: &self.api,
                handle,
            };
            // Use the API to register the target and profile before parsing
            // options. A CLI-style request without a positional source can
            // otherwise compile successfully without emitting target code.
            if !matches!(input, Input::Serialize) {
                let target = unsafe { (self.api.add_target)(handle, target_format) };
                if target < 0 {
                    return Err("could not register Slang target".into());
                }
                unsafe { (self.api.set_target_profile)(handle, target, profile); }
            }
            let status = unsafe { (request.api.options)(handle, argv.as_ptr(), argc) };
            request.check(status, "configure Slang request")?;
            if target_format == TARGET_SPIRV {
                let status = unsafe { (request.api.check_optimizer)(self.handle, PASS_THROUGH_SPIRV_OPT) };
                if status < 0 {
                    return Err(format!("Slang SPIR-V optimizer unavailable ({status:#x})"));
                }
            }
            let name = match input {
                Input::Direct => null(),
                Input::Serialize => c"djk".as_ptr(),
                Input::Link(bytes) => {
                    // Serialized bytes are immutable and live through request destruction.
                    let status = unsafe { (request.api.add_library)(handle, c"djk.slang-module".as_ptr(),
                        bytes.as_ptr().cast(), bytes.len()) };
                    request.check(status, "load Slang module")?;
                    c"djkValues".as_ptr()
                }
            };
            let unit = unsafe { (request.api.add_unit)(handle, SOURCE_SLANG, name) };
            if unit < 0 {
                return Err("could not register Slang translation unit".into());
            }
            unsafe {
                (request.api.add_source)(handle, unit, c"world.slang".as_ptr(), source.as_ptr());
            }
            // The library already contains exactly one registered entry.
            let entry_index = if matches!(input, Input::Link(_)) { 0 } else {
                unsafe { (request.api.add_entry)(handle, unit, entry.as_ptr(), stage as u32) }
            };
            if entry_index < 0 {
                return Err("could not register Slang shader entry".into());
            }
            let compile = super::ShaderProfile::new("slang.compile_api");
            let status = unsafe { (request.api.compile)(handle) };
            drop(compile);
            request.check(status, "compile Slang shader")?;
            let _extract = super::ShaderProfile::new("slang.extract_code");
            let mut len = 0usize;
            let bytes = if matches!(input, Input::Serialize) {
                unsafe { (request.api.container)(handle, &mut len) }
            } else { unsafe { (request.api.code)(handle, entry_index, &mut len) } };
            if bytes.is_null() || len == 0 || len > isize::MAX as usize
                || (!matches!(input, Input::Serialize) && target_format == TARGET_SPIRV && (len < 20 || len % 4 != 0)) {
                return Err("Slang returned missing or malformed target code".into());
            }
            // Slang owns the output; copy before the request is destroyed.
            Ok(unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len) }.to_vec())
        }
    }

    struct Request<'a> {
        api: &'a Api,
        handle: Handle,
    }
    impl Request<'_> {
        fn check(&self, status: ResultCode, operation: &str) -> Result<(), String> {
            if status >= 0 {
                return Ok(());
            }
            let diagnostic = unsafe { (self.api.diagnostics)(self.handle) };
            let text = if diagnostic.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(diagnostic) }
                    .to_string_lossy()
                    .into_owned()
            };
            Err(format!("{operation} ({status:#x}): {}", text.trim()))
        }
    }
    impl Drop for Request<'_> {
        fn drop(&mut self) {
            unsafe {
                (self.api.destroy_request)(self.handle);
            }
        }
    }

    pub fn compile_stage(
        source: &str,
        entry: &str,
        stage: Stage,
        defines: &BTreeMap<String, String>,
        flags: &[&str],
        profile: &str,
        version: &str,
    ) -> Result<Vec<u8>, String> {
        compile_input(source, entry, stage, defines, flags, profile, version, Input::Direct)
    }

    pub(super) fn compile_input(
        source: &str, entry: &str, stage: Stage, defines: &BTreeMap<String, String>,
        flags: &[&str], profile: &str, version: &str, input: Input<'_>,
    ) -> Result<Vec<u8>, String> {
        // One global session serves one compile at a time; independent
        // sessions compile concurrently. No request survives a call.
        let checkout = super::ShaderProfile::new("slang.session_checkout");
        let mut lease = Lease::checkout(version)?;
        drop(checkout);
        let compile = super::ShaderProfile::new("slang.request_total");
        let result = lease.session().compile_stage(source, entry, stage, defines, flags, profile, TARGET_SPIRV, input);
        drop(compile);
        let teardown = super::ShaderProfile::new("slang.session_return");
        drop(lease);
        drop(teardown);
        result
    }

    /// HLSL text for the DX12 route; the HAL compiles it with DXC once a
    /// pipeline layout gives it its registers.
    #[cfg(windows)]
    pub fn compile_hlsl(source: &str, entry: &str, stage: Stage,
        defines: &BTreeMap<String, String>, flags: &[&str], profile: &str,
        version: &str) -> Result<Vec<u8>, String> {
        let mut lease = Lease::checkout(version)?;
        lease.session().compile_stage(source, entry, stage, defines, flags, profile, TARGET_HLSL, Input::Direct)
    }

    /// Concurrent Slang sessions; pipeline workers beyond this wait for a
    /// returned session. Measured with Slang 2026.8: ~180-200 MiB private per
    /// session after first compile. Keep the existing peak bound; reuse the
    /// already-paid-for sessions across adjacent compilation batches only.
    const MAX_SESSIONS: usize = 6;
    /// While no frames compete for the CPU. A cold `baronshed_share` join went
    /// from 31 s to 27 s with 10; 14 gained nothing more.
    const MAX_SESSIONS_LOADING: usize = 10;
    /// While frames are shown, a compile waits this long for a session to come
    /// back before it pays for another one.
    const SPAWN_DELAY: Duration = Duration::from_millis(100);
    /// A process with no new misses for this long returns to zero sessions.
    /// No renderer frame polling, eager loads, or permanent idle memory.
    const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

    struct PoolState {
        idle: Vec<Session>,
        live: usize, // loading, leased, or idle
        retiring: usize, // destruction in progress, still counts toward limit
        waiting: usize,
        idle_since: Option<Instant>,
        failed: Option<String>,
    }
    static POOL: Mutex<PoolState> = Mutex::new(PoolState {
        idle: Vec::new(), live: 0, retiring: 0, waiting: 0,
        idle_since: None, failed: None,
    });
    static RETURNED: Condvar = Condvar::new();
    // Separate from worker notifications: the reaper must not steal a
    // session-return wakeup from a blocked compilation worker.
    static IDLE_CHANGED: Condvar = Condvar::new();

    fn pool() -> MutexGuard<'static, PoolState> {
        POOL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn reuse_enabled() -> bool {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        *ENABLED.get_or_init(|| {
            let requested = !std::env::var_os("DINURDOJK_SLANG_SESSION_REUSE")
                .is_some_and(|v| v == "0");
            let enabled = requested && std::thread::Builder::new()
                .name("slang-session-reaper".into())
                .spawn(reap_idle_sessions).is_ok();
            if super::ShaderProfile::enabled() {
                eprintln!("[SLANG SESSION POOL] reuse={enabled} max={MAX_SESSIONS} idle_timeout_ms={}",
                    if enabled { IDLE_TIMEOUT.as_millis() } else { 0 });
            }
            enabled
        })
    }

    // Called under POOL. Only wholly idle pools are detached. The retired
    // sessions remain counted until their DLL/session destruction completes.
    fn detach_idle(state: &mut PoolState) -> Vec<Session> {
        debug_assert_eq!(state.idle.len(), state.live);
        let freed = std::mem::take(&mut state.idle);
        state.live = 0;
        state.retiring += freed.len();
        state.idle_since = None;
        freed
    }

    fn destroy_idle(freed: Vec<Session>, phase: &'static str) {
        let count = freed.len();
        if count == 0 { return; }
        // Destruction may be expensive; do not hold the pool mutex.
        let profile = super::ShaderProfile::new(phase);
        drop(freed);
        drop(profile);
        let mut state = pool();
        state.retiring -= count;
        drop(state);
        RETURNED.notify_all();
    }

    fn reap_idle_sessions() {
        let mut state = pool();
        loop {
            if let Some(since) = state.idle_since {
                let remaining = IDLE_TIMEOUT.saturating_sub(since.elapsed());
                if remaining.is_zero() && state.idle.len() == state.live
                    && state.waiting == 0 {
                    let freed = detach_idle(&mut state);
                    drop(state);
                    destroy_idle(freed, "slang.session_destroy_idle");
                    state = pool();
                    continue;
                }
                if !remaining.is_zero() {
                    let (guard, _) = IDLE_CHANGED.wait_timeout(state, remaining)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    state = guard;
                    continue;
                }
            }
            state = IDLE_CHANGED.wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    struct Lease(Option<Session>);
    impl Lease {
        fn checkout(version: &str) -> Result<Self, String> {
            // Start the idle reaper lazily, only when a compile is needed.
            let _ = reuse_enabled();
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            let yields = crate::pipeline_jobs::compiles_yield();
            let most = if cores >= 16 && !yields { MAX_SESSIONS_LOADING } else { MAX_SESSIONS };
            let limit = cores.clamp(1, most);
            let mut state = pool();
            let mut waited = !yields;
            loop {
                if let Some(error) = &state.failed {
                    return Err(error.clone());
                }
                if let Some(session) = state.idle.pop() {
                    if state.idle_since.take().is_some() {
                        IDLE_CHANGED.notify_one();
                    }
                    drop(state);
                    let _reuse = super::ShaderProfile::new("slang.session_reuse");
                    return Ok(Self(Some(session)));
                }
                if state.live + state.retiring < limit && (state.live == 0 || waited) {
                    state.live += 1;
                    drop(state);
                    let load = super::ShaderProfile::new("slang.session_load");
                    let loaded = Session::load(version);
                    drop(load);
                    state = pool();
                    match loaded {
                        Ok(session) => return Ok(Self(Some(session))),
                        Err(error) => {
                            state.live -= 1;
                            RETURNED.notify_all();
                            // Without any working session this is permanent, as
                            // before; otherwise wait for an existing session.
                            if state.live == 0 {
                                state.failed = Some(error.clone());
                                return Err(error);
                            }
                        }
                    }
                    continue;
                }
                state.waiting += 1;
                if state.live + state.retiring < limit {
                    let (guard, timeout) = RETURNED.wait_timeout(state, SPAWN_DELAY)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    state = guard;
                    waited = timeout.timed_out();
                } else {
                    state = RETURNED.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner());
                }
                state.waiting -= 1;
            }
        }

        fn session(&mut self) -> &mut Session {
            self.0.as_mut().expect("leased Slang session")
        }
    }
    impl Drop for Lease {
        fn drop(&mut self) {
            let Some(session) = self.0.take() else { return };
            let mut state = pool();
            state.idle.push(session);
            let quiescent = state.idle.len() == state.live && state.waiting == 0;
            let freed = if quiescent && !reuse_enabled() {
                // A/B control: original destroy-at-end-of-burst policy.
                detach_idle(&mut state)
            } else {
                if quiescent {
                    state.idle_since = Some(Instant::now());
                    IDLE_CHANGED.notify_one();
                }
                Vec::new()
            };
            drop(state);
            RETURNED.notify_one();
            destroy_idle(freed, "slang.session_destroy_burst");
        }
    }
}

// Opt-in benchmark harness. No production rendering or persistence policy changes.
pub fn gpl_bench_map() -> Option<&'static str> {
    static MAP: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        if std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT").is_none() { return None; }
        std::env::var("DINURDOJK_GPL_BENCH_MAP").ok().filter(|s| !s.is_empty())
    }).as_deref()
}

pub fn gpl_bench_stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_micros()
}

// Diagnostic-only host timings. Nested spans are inclusive; do not sum them
// across levels or interpret worker totals as elapsed wall time.
#[must_use]
pub struct ShaderProfile {
    phase: &'static str,
    start: Option<std::time::Instant>,
}
impl ShaderProfile {
    pub fn enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("DINURDOJK_SHADER_PROFILE")
            .is_some_and(|v| v == "1"))
    }
    pub fn new(phase: &'static str) -> Self {
        Self { phase, start: Self::enabled().then(std::time::Instant::now) }
    }
}
impl Drop for ShaderProfile {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            let elapsed = start.elapsed();
            let end_us = gpl_bench_stamp();
            eprintln!("[SHADER PROFILE] phase={} thread={:?} ms={:.3} end_us={end_us}",
                self.phase, std::thread::current().id(), elapsed.as_secs_f64() * 1000.0);
        }
    }
}
