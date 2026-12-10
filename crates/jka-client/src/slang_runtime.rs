//! In-process, pinned Slang compiler for generated Vulkan and DX12 stages.
//! Never consult PATH, the game/mod search paths, or launch an executable.
use std::collections::BTreeMap;

// SlangStage values from the same pinned slang.h as the fragment route.
#[derive(Clone, Copy)]
pub(crate) enum Stage { Vertex = 1, Fragment = 5, Compute = 6 }

pub(crate) fn compile_fragment(
    source: &str, entry: &str, defines: &BTreeMap<String, String>,
    flags: &[&str], profile: &str, version: &str,
) -> Result<Vec<u8>, String> {
    compile_stage(source, entry, Stage::Fragment, defines, flags, profile, version)
}

#[cfg(not(windows))]
pub(crate) fn compile_stage(
    _source: &str,
    _entry: &str,
    _stage: Stage,
    _defines: &BTreeMap<String, String>,
    _flags: &[&str],
    _profile: &str,
    _version: &str,
) -> Result<Vec<u8>, String> {
    Err("bundled in-process Slang is currently Windows-only".into())
}

#[cfg(windows)]
pub(crate) use windows::{compile_stage, compile_dxil};

#[cfg(windows)]
mod windows {
    use super::{BTreeMap, Stage};
    use std::{
        ffi::{c_char, c_void, CStr, CString},
        os::windows::ffi::OsStrExt,
        path::Path,
        ptr::{null, null_mut},
        sync::{Condvar, Mutex, MutexGuard},
    };
    use windows_sys::Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        },
    };

    // These are the official C exports from the pinned v2026.8 slang.h and
    // slang-deprecated.h, not handwritten C++ object layouts. Keep the small
    // compatibility surface version-pinned; it is deprecated upstream.
    type Handle = *mut c_void;
    type ResultCode = i32;
    const SOURCE_SLANG: i32 = 1;
    const TARGET_SPIRV: i32 = 6;
    const TARGET_DXIL: i32 = 10;
    const PASS_THROUGH_SPIRV_OPT: i32 = 11;

    struct Dll(HMODULE);
    impl Dll {
        fn load(path: &Path) -> Result<Self, String> {
            if !path.is_absolute() || !path.is_file() {
                return Err(format!("missing Slang runtime: {}", path.display()));
            }
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // Resolve imports only beside the selected DLL or in System32.
            let module = unsafe {
                LoadLibraryExW(
                    wide.as_ptr(),
                    null_mut(),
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
    }
    impl Drop for Dll {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.0);
            }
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
    }
    impl Api {
        fn load(dll: &Dll) -> Result<Self, String> {
            macro_rules! symbol {
                ($name:literal) => {{
                    let address = unsafe { GetProcAddress(dll.0, concat!($name, "\0").as_ptr()) }
                        .ok_or_else(|| {
                        concat!("Slang DLL missing export ", $name).to_owned()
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
            })
        }
    }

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
            let compiler_path = crate::dependency_dll::path("slang-compiler.dll")?;
            let optimizer_path = crate::dependency_dll::path("slang-glslang.dll")?;
            // Slang's downstream loader adds the platform extension itself.
            let optimizer_stem = optimizer_path.with_extension("");
            let optimizer_arg = CString::new(
                optimizer_stem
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
            let _dxil_dependencies = if target_format == TARGET_DXIL {
                let validator = crate::dependency_dll::path("dxil.dll")?;
                let compiler = crate::dependency_dll::path("dxcompiler.dll")?;
                let stem = compiler.with_extension("");
                args.push(c"-dxc-path".to_owned());
                args.push(CString::new(stem.to_str().ok_or("DXC path is not UTF-8")?)
                    .map_err(|_| "NUL in DXC path")?);
                // The downstream loader adds the platform DLL extension. Load
                // both exact client-owned libraries before Slang opens DXC.
                Some((Dll::load(&validator)?, Dll::load(&compiler)?))
            } else { None };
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
            let target = unsafe { (self.api.add_target)(handle, target_format) };
            if target < 0 {
                return Err("could not register Slang target".into());
            }
            unsafe {
                (self.api.set_target_profile)(handle, target, profile);
            }
            let status = unsafe { (request.api.options)(handle, argv.as_ptr(), argc) };
            request.check(status, "configure Slang request")?;
            if target_format == TARGET_SPIRV {
                let status = unsafe { (request.api.check_optimizer)(self.handle, PASS_THROUGH_SPIRV_OPT) };
                if status < 0 {
                    return Err(format!("Slang SPIR-V optimizer unavailable ({status:#x})"));
                }
            }
            let unit = unsafe { (request.api.add_unit)(handle, SOURCE_SLANG, null()) };
            if unit < 0 {
                return Err("could not register Slang translation unit".into());
            }
            unsafe {
                (request.api.add_source)(handle, unit, c"world.slang".as_ptr(), source.as_ptr());
            }
            let entry_index =
                unsafe { (request.api.add_entry)(handle, unit, entry.as_ptr(), stage as u32) };
            if entry_index < 0 {
                return Err("could not register Slang shader entry".into());
            }
            let status = unsafe { (request.api.compile)(handle) };
            request.check(status, "compile Slang shader")?;
            let mut len = 0usize;
            let bytes = unsafe { (request.api.code)(handle, entry_index, &mut len) };
            if bytes.is_null() || len == 0 || len > isize::MAX as usize
                || (target_format == TARGET_SPIRV && (len < 20 || len % 4 != 0)) {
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

    pub(crate) fn compile_stage(
        source: &str,
        entry: &str,
        stage: Stage,
        defines: &BTreeMap<String, String>,
        flags: &[&str],
        profile: &str,
        version: &str,
    ) -> Result<Vec<u8>, String> {
        // One global session serves one compile at a time; independent
        // sessions compile concurrently. No request survives a call.
        let mut lease = Lease::checkout(version)?;
        lease.session().compile_stage(source, entry, stage, defines, flags, profile, TARGET_SPIRV)
    }

    /// Slang owns downstream DXC compilation; no application HLSL emission.
    pub(crate) fn compile_dxil(source: &str, entry: &str, stage: Stage,
        defines: &BTreeMap<String, String>, flags: &[&str], profile: &str,
        version: &str) -> Result<Vec<u8>, String> {
        let mut lease = Lease::checkout(version)?;
        lease.session().compile_stage(source, entry, stage, defines, flags, profile, TARGET_DXIL)
    }

    /// Concurrent Slang sessions during a burst of cache misses; pipeline
    /// workers beyond this wait for a returned session. Measured with Slang
    /// 2026.8 on the lean world shader: ~100 ms and ~180-200 MiB private per
    /// session (creation plus first compile), ~380 ms per compile, and the
    /// memory returns on destroy. All sessions are freed when the burst ends.
    const MAX_SESSIONS: usize = 6;
    /// Before creating another session, wait this long (about one session's
    /// creation cost) for a busy one to come back. Short compiles then share
    /// sessions; only long ones (~380 ms) spread across new sessions.
    const SPAWN_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

    struct PoolState {
        idle: Vec<Session>,
        live: usize,
        waiting: usize,
        failed: Option<String>,
    }
    static POOL: Mutex<PoolState> =
        Mutex::new(PoolState { idle: Vec::new(), live: 0, waiting: 0, failed: None });
    static RETURNED: Condvar = Condvar::new();

    fn pool() -> MutexGuard<'static, PoolState> {
        POOL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    struct Lease(Option<Session>);
    impl Lease {
        fn checkout(version: &str) -> Result<Self, String> {
            let limit = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, MAX_SESSIONS);
            let mut state = pool();
            let mut waited = false;
            loop {
                if let Some(error) = &state.failed {
                    return Err(error.clone());
                }
                if let Some(session) = state.idle.pop() {
                    return Ok(Self(Some(session)));
                }
                if state.live < limit && (state.live == 0 || waited) {
                    state.live += 1;
                    drop(state);
                    let loaded = Session::load(version);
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
                if state.live < limit {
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
            // Burst over (nothing leased, nobody waiting): free every session,
            // outside the lock. A warm cache never needs one, and the next
            // miss pays ~100 ms to create it again.
            let freed = if state.idle.len() == state.live && state.waiting == 0 {
                state.live = 0;
                std::mem::take(&mut state.idle)
            } else {
                Vec::new()
            };
            drop(state);
            RETURNED.notify_one();
            drop(freed);
        }
    }
}
