//! Read-only JKA virtual asset search path with PK3/PK4, Rend2 companion ZIP, and loose-file support.
//!
//! Search order follows the useful core of JKA/OpenJK semantics for this client:
//! the active game/mod directory is searched before base, and within each game
//! directory PK3/PK4 files take precedence over loose files. Later-sorting
//! package names override earlier ones; downloaded `dl_*.pk3` archives win
//! within their directory only when the current server references their checksum.
//! Every caller uses package-relative qpaths such as
//! `maps/mp/ffa3.bsp`, `textures/foo/bar.tga`, or `shaders/common.shader`.
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    ffi::OsString,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::AtomicUsize,
        Arc, Mutex, PoisonError,
    },
    time::{Duration, SystemTime},
};

mod jk2_compatibility;

#[derive(Debug)]
pub struct Asset {
    pub bytes: Vec<u8>,
    /// The physical file that supplied this asset: a `.pk3`/`.pk4` archive or a
    /// loose file beneath the active game/base directory.
    pub source: PathBuf,
}

#[derive(Debug, Clone)]
enum Provider {
    /// `entry` is the zip entry number, so reads skip the name hash lookup and
    /// the index does not need to keep a second copy of every entry name.
    Archive { archive: usize, entry: usize },
    Loose { path: PathBuf },
}

/// One normalized qpath and every provider of it, highest priority first.
#[derive(Debug)]
struct IndexEntry {
    key: String,
    first: Provider,
    rest: Vec<Provider>,
}

impl IndexEntry {
    fn providers(&self) -> impl Iterator<Item = &Provider> {
        std::iter::once(&self.first).chain(self.rest.iter())
    }
}

/// The immutable, shareable namespace of a set of search directories. Building
/// it reads every PK3 central directory, which dominates startup, so it is built
/// in parallel and cached process-wide (see [`shared_index`]).
#[derive(Debug)]
struct VfsIndex {
    jk2_version: Option<u8>,
    jk2_pure: Option<Arc<crate::jk2_pure::Jk2PurePolicy>>,
    archive_paths: Vec<PathBuf>,
    /// Entry count of each archive when it was indexed, to detect an archive
    /// that was replaced on disk before a lazily opened handle reads from it.
    archive_lens: Vec<usize>,
    /// File size and modification time of each archive when it was indexed.
    /// A new handle reuses `archive_metadata` only while these still match.
    archive_identity: Vec<ArchiveIdentity>,
    /// Each archive's parsed central directory, shared by every handle opened
    /// on it (see `open_shared_archive`). Holding it here also keeps the
    /// process-wide metadata cache entry alive while this index is mounted.
    archive_metadata: Vec<Arc<zip::read::ZipArchiveMetadata>>,
    /// Whether each archive is a retail `assets0..assets3.pk3`.
    archive_stock: Vec<bool>,
    /// Sorted by key, keys unique.
    entries: Vec<IndexEntry>,
    search_dirs: Vec<PathBuf>,
    /// Parsed archive handles returned by dropped `AssetSearchPath`s, per
    /// archive. Parsing a large PK3's central directory costs tens of
    /// milliseconds, so short-lived views reuse a parsed handle instead.
    idle_archives: Vec<Mutex<Vec<zip::ZipArchive<File>>>>,
}

/// Idle handles kept per archive; more concurrent readers just open their own.
/// Opening one parses the archive's whole central directory, so enough are kept
/// for every map worker to read textures at once.
const MAX_IDLE_ARCHIVE_HANDLES: usize = 16;

/// `(file size, modification time)`: the identity a parsed central directory
/// is valid for.
type ArchiveIdentity = (u64, Option<SystemTime>);

fn archive_identity(file: &File) -> std::io::Result<ArchiveIdentity> {
    let metadata = file.metadata()?;
    Ok((metadata.len(), metadata.modified().ok()))
}

/// Parsed central directories, shared by every handle and every index over the
/// same unchanged file. Parsing a large PK3 costs tens of milliseconds; before
/// this, each of the 16 texture readers and each fs_game index re-parsed every
/// archive it touched (49 parses = 4.7 s of worker CPU for one menu map).
/// Weak: an archive that no mounted index uses is not retained.
type ArchiveMetadataCache =
    HashMap<(PathBuf, ArchiveIdentity), std::sync::Weak<zip::read::ZipArchiveMetadata>>;

fn archive_metadata_cache() -> &'static Mutex<ArchiveMetadataCache> {
    static CACHE: std::sync::OnceLock<Mutex<ArchiveMetadataCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// Open `path`, parsing its central directory only if no live index or handle
/// already parsed this exact file (same size and modification time). The
/// parse reads through a buffer: the zip crate reads each entry header with
/// several small reads, which on a bare `File` are separate syscalls.
fn open_shared_archive(
    path: &Path,
) -> Result<(zip::ZipArchive<File>, ArchiveIdentity), Box<dyn Error>> {
    let file = File::open(path)?;
    let identity = archive_identity(&file)?;
    let key = (path.to_path_buf(), identity);
    let cached = archive_metadata_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .and_then(std::sync::Weak::upgrade);
    let metadata = match cached {
        Some(metadata) => metadata,
        None => {
            let parsed = zip::ZipArchive::new(std::io::BufReader::with_capacity(
                64 * 1024,
                File::open(path)?,
            ))?
            .metadata();
            let mut cache = archive_metadata_cache().lock().unwrap_or_else(PoisonError::into_inner);
            cache.retain(|_, weak| weak.strong_count() > 0);
            cache.insert(key, Arc::downgrade(&parsed));
            parsed
        }
    };
    Ok((with_archive_metadata(file, metadata), identity))
}

/// A handle over `file` that reuses an already parsed central directory.
fn with_archive_metadata(
    file: File,
    metadata: Arc<zip::read::ZipArchiveMetadata>,
) -> zip::ZipArchive<File> {
    // SAFETY (API contract, not memory safety): zip requires `metadata` to
    // describe `file`. Every caller passes metadata parsed from the same path
    // whose size and modification time it has just checked to be unchanged,
    // and each read also verifies the entry name it finds at the indexed slot.
    unsafe { zip::ZipArchive::unsafe_new_with_metadata(file, metadata) }
}

/// Process-wide count and total time of archive handles opened (as opposed to
/// reused from an idle pool); see [`archive_open_stats`].
static ARCHIVE_OPENS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ARCHIVE_OPEN_MICROS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `(handles opened, milliseconds spent opening them)` since process start.
pub fn archive_open_stats() -> (u64, f64) {
    (
        ARCHIVE_OPENS.load(std::sync::atomic::Ordering::Relaxed),
        ARCHIVE_OPEN_MICROS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0,
    )
}

impl VfsIndex {
    fn find(&self, key: &str) -> Option<&IndexEntry> {
        self.entries
            .binary_search_by(|entry| entry.key.as_str().cmp(key))
            .ok()
            .map(|index| &self.entries[index])
    }
}

/// The physical game directory that owns writable game-relative output.
///
/// This is deliberately the same active-game decision used by the VFS: an
/// active `fs_game` owns screenshots, demos, downloaded content and caches;
/// otherwise those writes belong to `base`. Engine-global state such as the
/// process log is intentionally outside this policy.
pub fn active_game_directory<'a>(base: &'a Path, game: Option<&'a Path>) -> &'a Path {
    game.unwrap_or(base)
}

/// Resolve a server/demo `fs_game` value to a sibling of the base game directory.
///
/// JKA treats `fs_game` as a single game-directory name, not an arbitrary path.
/// Keeping that rule here prevents a remote server from making the client search
/// outside GameData. Empty/`base` means the stock base game.
pub fn resolve_fs_game_directory(base: &Path, value: &[u8]) -> Result<Option<PathBuf>, String> {
    resolve_fs_game_in(base.parent().unwrap_or(base), value)
}

/// Case-insensitive path equality without touching the disk.
fn same_path(a: &Path, b: &Path) -> bool {
    let lower = |p: &Path| p.components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).collect::<Vec<_>>();
    lower(a) == lower(b)
}

/// Resolve a server-selected mod inside the active game's dedicated root.
/// Mod names are not rewritten, but a name that would land on the *other*
/// game's configured root (e.g. JK2's root sitting beside JKA's mods) is
/// rejected: downloads write into the active fs_game directory.
pub fn resolve_fs_game_directory_for_roots(
    base: &Path, value: &[u8], roots: &FilesystemRoots,
) -> Result<Option<PathBuf>, String> {
    let jk2 = roots.active_jk2.is_some();
    let game_root = if jk2 {
        jk2_root_directory(base, roots).ok_or("JK2 needs fs_jk2basepath to be set")?
    } else {
        base.parent().unwrap_or(base).to_path_buf()
    };
    let resolved = resolve_fs_game_in(&game_root, value)?;
    if let Some(dir) = &resolved {
        let jka_base_root = base.parent().unwrap_or(base).to_path_buf();
        let others = if jk2 {
            [Some(&jka_base_root), roots.homepath.as_ref(), roots.cdpath.as_ref()]
        } else {
            [roots.jk2basepath.as_ref(), roots.jk2homepath.as_ref(), roots.jk2cdpath.as_ref()]
        };
        if others.into_iter().flatten().any(|root| same_path(dir, root)) {
            return Err(format!("reserved fs_game directory: {:?}", dir.file_name().unwrap_or_default()));
        }
    }
    Ok(resolved)
}

/// The remote fs_game is the physical mod directory name, unchanged.
pub fn fs_game_name(game: Option<&Path>) -> String {
    game.and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "base".to_owned())
}

/// The executable root supplied at bootstrap. Tests and standalone asset
/// tooling that never set it assume the default layout, where the JKA root
/// (the parent of base/) is the executable directory.
fn client_install_directory(base: &Path, roots: &FilesystemRoots) -> PathBuf {
    roots.client_install.clone().unwrap_or_else(|| base.parent().unwrap_or(base).to_path_buf())
}

/// Installed JK2 root (containing base/ and regular mod directories). There is
/// no default: with fs_jk2basepath unset JK2 mode is simply unavailable.
pub fn jk2_root_directory(_base: &Path, roots: &FilesystemRoots) -> Option<PathBuf> {
    roots.jk2basepath.clone()
}

/// Optional writable overlay roots, one per game (`fs_homepath` for JKA,
/// `fs_jk2homepath` for JK2). Each is a root like the install root: it holds
/// base/ and mod folders directly, so the two must be different folders.
pub fn game_home_root(roots: &FilesystemRoots, jk2: bool) -> Option<PathBuf> {
    if jk2 { roots.jk2homepath.clone() } else { roots.homepath.clone() }
}

fn resolve_fs_game_in(game_data: &Path, value: &[u8]) -> Result<Option<PathBuf>, String> {
    let name = std::str::from_utf8(value)
        .map_err(|_| "fs_game is not valid UTF-8".to_owned())?
        .trim();
    if name.is_empty() || name.eq_ignore_ascii_case("base") {
        return Ok(None);
    }
    if name.len() > 63
        || name == "."
        || name == ".."
        || name.bytes().any(|byte| byte < 0x20 || byte == 0x7f)
        || name.contains(['/', '\\', ':'])
    {
        return Err(format!("invalid fs_game directory: {name:?}"));
    }
    // With the executable directory as the JKA root, the client-owned folder
    // is a sibling of the mods. A server must never reach it (downloads write
    // into the active fs_game directory).
    if name.eq_ignore_ascii_case(DINURDOJK_DIRECTORY) {
        return Err(format!("reserved fs_game directory: {name:?}"));
    }
    let candidate = game_data.join(name);

    // Look up the on-disk spelling first. Windows resolves paths
    // case-insensitively at the OS level, so a direct `candidate.is_dir()`
    // check would silently accept the requested casing even when it differs
    // from the real directory name; scanning here keeps the resolved path
    // faithful to what is actually on disk on every host.
    if let Ok(entries) = fs::read_dir(game_data) {
        for entry in entries.flatten() {
            if entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir())
                && entry.file_name().to_string_lossy().eq_ignore_ascii_case(name)
            {
                return Ok(Some(entry.path()));
            }
        }
    }

    if candidate.is_dir() {
        return Ok(Some(candidate));
    }
    Ok(Some(candidate))
}

/// Filesystem roots configured by the client. Both game roots contain `base/`
/// and unprefixed mod folders; CD paths are base-only read-only fallbacks.
/// These settings never cause a PK3 to be unpacked or a DLL to be executed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesystemRoots {
    /// Optional JKA installation root (containing base/), applied at startup.
    pub basepath: Option<PathBuf>,
    /// Executable installation root supplied at startup; never serialized.
    pub client_install: Option<PathBuf>,
    /// Optional JKA writable overlay root (holds base/ and mod folders directly).
    pub homepath: Option<PathBuf>,
    /// Extra, lowest-priority read-only root (usually a shared retail install).
    pub cdpath: Option<PathBuf>,
    /// JK2 installation root containing base/; JK2 is unavailable while unset.
    pub jk2basepath: Option<PathBuf>,
    /// Optional JK2 writable overlay root (JK2's counterpart of `homepath`).
    pub jk2homepath: Option<PathBuf>,
    /// Separate read-only JK2 retail GameData root; never mounted by JKA.
    pub jk2cdpath: Option<PathBuf>,
    /// Session-only JK2 asset version: 2 for 1.02, 4 for 1.04. Never persisted.
    pub active_jk2: Option<u8>,
    /// Immutable session-only JK2 pure policy; never saved in user settings.
    pub jk2_pure: Option<Arc<crate::jk2_pure::Jk2PurePolicy>>,
    /// Optional JKA-only, highest-priority readable and writable asset layer: fs_basepath/<name>/.
    pub forcegame: Option<String>,
    /// Optional JK2-only counterpart: fs_jk2basepath/<name>/.
    pub jk2forcegame: Option<String>,
}

#[derive(Debug, Clone)]
struct InstalledFilesystemRoots {
    base: PathBuf,
    roots: FilesystemRoots,
}

// A single executable owns one filesystem. Storing its active roots here lets
// map workers, the renderer and presenters keep using open_game(base, game)
// without silently bypassing newly configured layers.
static FILESYSTEM_ROOTS: std::sync::OnceLock<std::sync::RwLock<Option<InstalledFilesystemRoots>>> =
    std::sync::OnceLock::new();

pub fn configure_filesystem_roots(base: &Path, roots: FilesystemRoots) {
    let _writer = package_policy_writer().lock().unwrap_or_else(PoisonError::into_inner);
    let lock = FILESYSTEM_ROOTS.get_or_init(|| std::sync::RwLock::new(None));
    *lock.write().unwrap_or_else(PoisonError::into_inner) =
        Some(InstalledFilesystemRoots { base: base.to_path_buf(), roots: roots.clone() });
    configure_package_policy(base, &roots);
}

/// The JK2 version whose filesystem is installed (live JK2 or JK2 demo), if any.
pub fn active_jk2() -> Option<u8> {
    FILESYSTEM_ROOTS
        .get()
        .and_then(|lock| lock.read().ok())
        .and_then(|state| state.as_ref().and_then(|state| state.roots.active_jk2))
}

pub fn configured_filesystem_roots(base: &Path) -> FilesystemRoots {
    FILESYSTEM_ROOTS
        .get()
        .and_then(|lock| lock.read().ok())
        .and_then(|state| state.as_ref().filter(|state| state.base == base).map(|state| state.roots.clone()))
        .unwrap_or_default()
}

/// Inventory of an installed archive, including disabled ones. The inventory
/// scans directory entries only: opening this page does not decode any PK3s.
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub path: PathBuf,
    pub directory: PathBuf,
    pub bytes: u64,
    pub stock: bool,
    pub enabled: bool,
}

#[derive(Default)]
struct PackagePolicy {
    disabled: HashSet<PathBuf>,
    jk2_version: Option<u8>,
    jk2_pure: Option<Arc<crate::jk2_pure::Jk2PurePolicy>>,
    /// Server/demo `sv_referencedPaks` checksums that authorize `dl_` mounts.
    server_referenced: Arc<HashSet<i32>>,
    generation: u64,
}

// Serialize root reconfiguration and policy saves without holding the policy
// read/write lock during filesystem I/O (VFS readers keep their existing path).
fn package_policy_writer() -> &'static Mutex<()> {
    static WRITER: Mutex<()> = Mutex::new(());
    &WRITER
}

fn package_policy() -> &'static std::sync::RwLock<PackagePolicy> {
    static POLICY: std::sync::OnceLock<std::sync::RwLock<PackagePolicy>> = std::sync::OnceLock::new();
    POLICY.get_or_init(Default::default)
}

/// A process-wide package policy shared by every VFS reader and the pure/
/// download scanners. Paths are fully-qualified to distinguish identically
/// named PK3s in different roots and game directories.
pub fn package_enabled(path: &Path) -> bool {
    let references = {
        let state = package_policy().read().unwrap_or_else(PoisonError::into_inner);
        if !(is_stock_asset_archive(path) || !state.disabled.contains(path))
            || !state.jk2_pure.as_ref().is_none_or(|pure| pure.allows_package(path))
        {
            return false;
        }
        Arc::clone(&state.server_referenced)
    };
    !is_server_download(path)
        || (!references.is_empty()
            && crate::pak_checksum::pk3_checksum(path)
                .is_ok_and(|checksum| references.contains(&checksum)))
}

/// Download inventory includes installed `dl_` archives even when this
/// session has not authorized them for mounting yet.
pub fn package_available_for_download(path: &Path) -> bool {
    let state = package_policy().read().unwrap_or_else(PoisonError::into_inner);
    (is_stock_asset_archive(path) || !state.disabled.contains(path))
        && state.jk2_pure.as_ref().is_none_or(|pure| pure.allows_package(path))
}

fn is_server_download(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pk3"))
        && path.file_name().and_then(|name| name.to_str())
            .is_some_and(|name| name.to_ascii_lowercase().starts_with("dl_"))
}

/// Sort higher-priority packages first, matching the OpenJK mount order.
pub fn compare_package_mount_priority(a: &Path, b: &Path) -> std::cmp::Ordering {
    let lower_name = |path: &Path| path.file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    is_server_download(b).cmp(&is_server_download(a))
        .then_with(|| lower_name(b).cmp(&lower_name(a)))
}

/// Set the package checksums referenced by the active server or demo. Empty
/// references unmount every downloaded `dl_` package.
///
/// Returns whether the *mounted package set* changed, not merely the list.
/// The list only gates installed `dl_` archives, so a new list that mounts and
/// unmounts exactly the same archives in every indexed search directory leaves
/// each VFS namespace byte-identical. Indexes, and work prepared against them,
/// stay valid; no generation bump forces a rebuild.
pub fn set_server_referenced_paks(checksums: &[i32]) -> bool {
    let new = checksums.iter().copied().collect::<HashSet<_>>();
    let (old, disabled) = {
        let state = package_policy().read().unwrap_or_else(PoisonError::into_inner);
        if *state.server_referenced == new {
            return false;
        }
        (Arc::clone(&state.server_referenced), state.disabled.clone())
    };
    let mounts_changed = referenced_mounts_differ(&old, &new, &disabled);
    let mut state = package_policy().write().unwrap_or_else(PoisonError::into_inner);
    state.server_referenced = Arc::new(new);
    if mounts_changed {
        state.generation = state.generation.wrapping_add(1);
    }
    mounts_changed
}

/// Whether any installed `dl_` archive in an already-indexed search directory
/// is mounted under exactly one of the two reference sets, using the same rule
/// as `plan_sources`. Directories never indexed are built fresh with the new
/// set anyway. Conservative (`true`) when indexes are not cached or a package
/// cannot be inspected; the JK2 pure filter is deliberately not applied here
/// (it is per index), which can only report extra changes, never miss one.
fn referenced_mounts_differ(
    old: &HashSet<i32>,
    new: &HashSet<i32>,
    disabled: &HashSet<PathBuf>,
) -> bool {
    if !index_cache_enabled() {
        return true;
    }
    let dirs = {
        let cache = index_cache().lock().unwrap_or_else(PoisonError::into_inner);
        cache.keys().flat_map(|(dirs, _)| dirs.iter().cloned()).collect::<std::collections::BTreeSet<_>>()
    };
    for dir in dirs {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return true,
        };
        for entry in entries {
            let Ok(entry) = entry else { return true };
            let path = entry.path();
            if !is_server_download(&path) || !is_archive_package(&path)
                || !entry.file_type().is_ok_and(|kind| kind.is_file())
                || disabled.contains(&path)
            {
                continue;
            }
            let Ok(checksum) = crate::pak_checksum::pk3_checksum(&path) else { return true };
            let mounted = |set: &HashSet<i32>| !set.is_empty() && set.contains(&checksum);
            if mounted(old) != mounted(new) {
                return true;
            }
        }
    }
    false
}

/// Force the next VFS lookup to rebuild its index after an autodownload.
/// A newly installed PK3 may not change a directory's timestamp on all
/// filesystems, so directory fingerprinting alone cannot detect it reliably.
/// This preserves the current server's checksum-gated dl_ mount policy.
pub fn invalidate_installed_package_index() {
    let mut state = package_policy().write().unwrap_or_else(PoisonError::into_inner);
    state.generation = state.generation.wrapping_add(1);
}

pub fn disabled_package_paths() -> HashSet<PathBuf> {
    package_policy().read().unwrap_or_else(PoisonError::into_inner).disabled.clone()
}

fn disabled_packages_path(base: &Path, roots: &FilesystemRoots) -> PathBuf {
    // A single per-installation policy, independent of current fs_game or
    // fs_forcegame. All sessions read the same enabled/disabled package set.
    dinurdojk_directory_for(base, roots).join("pk3-disabled.txt")
}

fn read_disabled_packages(path: &Path) -> HashSet<PathBuf> {
    let Ok(text) = fs::read_to_string(path) else { return HashSet::new() };
    text.lines().filter(|line| !line.trim().is_empty())
        .map(PathBuf::from).filter(|path| !is_stock_asset_archive(path)).collect()
}

/// Install the persisted policy before the first VFS prewarm. Reconfiguring
/// roots (mainly tests and standalone tools) re-reads the corresponding file.
fn configure_package_policy(base: &Path, roots: &FilesystemRoots) {
    let path = disabled_packages_path(base, roots);
    let disabled = read_disabled_packages(&path);
    let mut state = package_policy().write().unwrap_or_else(PoisonError::into_inner);
    state.disabled = disabled;
    state.jk2_version = roots.active_jk2;
    state.jk2_pure = if roots.active_jk2.is_some() { roots.jk2_pure.clone() } else { None };
    state.generation = state.generation.wrapping_add(1);
}

/// Persist and atomically apply a new disabled set. Reject stock archives and
/// unknown paths: remote-controlled filesystem names must never become writes.
/// The caller follows this with fs_restart to refresh existing readers.
pub fn apply_disabled_packages(base: &Path, game: Option<&Path>, requested: &HashSet<PathBuf>) -> Result<(), String> {
    let _writer = package_policy_writer().lock().unwrap_or_else(PoisonError::into_inner);
    let roots = configured_filesystem_roots(base);
    let directories = filesystem_search_dirs(base, game, &roots);
    let mut installed = HashSet::new();
    for dir in &directories {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_file()) && is_archive_package(&entry.path()) {
                    installed.insert(entry.path());
                }
            }
        }
    }
    // Keep disabled packages belonging to an inactive mod/root, provided they
    // were already saved. Their membership remains immutable from this menu.
    let current = disabled_package_paths();
    for path in requested {
        if is_stock_asset_archive(path) || (!installed.contains(path) && !current.contains(path)) {
            return Err(format!("cannot disable unknown or required archive: {}", path.display()));
        }
    }
    let path = disabled_packages_path(base, &roots);
    let mut lines = requested.iter().collect::<Vec<_>>();
    lines.sort();
    let contents = lines.into_iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    crate::persistence::replace_bytes(&path, contents.as_bytes(), true)
        .map_err(|e| format!("could not save {}: {e}", path.display()))?;
    let mut state = package_policy().write().unwrap_or_else(PoisonError::into_inner);
    state.disabled = requested.clone();
    state.generation = state.generation.wrapping_add(1);
    Ok(())
}


/// Every visible PK3/PK4 (and Rend2 companion ZIP) in VFS order, including disabled packages.
pub fn installed_packages(base: &Path, game: Option<&Path>) -> Vec<PackageInfo> {
    let roots = configured_filesystem_roots(base);
    let mut packages = Vec::new();
    for directory in filesystem_search_dirs(base, game, &roots) {
        let Ok(entries) = fs::read_dir(&directory) else { continue };
        let mut layer = entries.flatten().filter_map(|entry| {
            if !entry.file_type().ok()?.is_file() || !is_archive_package(&entry.path()) { return None; }
            let path = entry.path();
            Some(PackageInfo { bytes: entry.metadata().ok()?.len(),
                stock: is_stock_asset_archive(&path), enabled: package_enabled(&path),
                directory: directory.clone(), path })
        }).collect::<Vec<_>>();
        layer.sort_by_key(|info| std::cmp::Reverse(info.path.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase())));
        packages.extend(layer);
    }
    packages
}

/// Resolve game-owned writes using the same highest-priority forcegame layer
/// as reads. If no forcegame is configured, use the ordinary active fs_game
/// (or base) under its writable home/install root. CD roots are never writable.
/// Server-managed PK3 downloads are the exception; they keep fs_game paths.
pub fn game_write_directory(base: &Path, game: Option<&Path>) -> PathBuf {
    let roots = configured_filesystem_roots(base);
    filesystem_write_directory(base, game, &roots)
}

/// Pure counterpart for testing and for callers that already know the roots.
pub fn filesystem_write_directory(base: &Path, game: Option<&Path>, roots: &FilesystemRoots) -> PathBuf {
    if let Some(forced) = filesystem_forcegame_directory(base, roots, roots.active_jk2.is_some()) {
        return forced;
    }
    filesystem_unforced_write_directory(base, game, roots)
}

/// Physical fs_game/base write destination, bypassing forcegame. Only server
/// downloads need this: referenced PK3s must retain their server-specified
/// base/mod directory and honor the game's optional homepath.
pub fn filesystem_unforced_write_directory(base: &Path, game: Option<&Path>, roots: &FilesystemRoots) -> PathBuf {
    let jk2 = roots.active_jk2.is_some();
    let root = game_home_root(roots, jk2).unwrap_or_else(|| if jk2 {
        // JK2 cannot start without fs_jk2basepath (see missing_jk2_stock_archive),
        // so this fallback is unreachable in play; it must still never be a
        // JKA directory. Park any stray write in the regenerable cache.
        jk2_root_directory(base, roots)
            .unwrap_or_else(|| dinurdojk_cache_directory_for(base, roots).join("jk2-unconfigured"))
    } else {
        base.parent().unwrap_or(base).to_path_buf()
    });
    root.join(game.and_then(Path::file_name).unwrap_or_else(|| std::ffi::OsStr::new("base")))
}

/// Client-owned data beside the executable, never inside either game's mod
/// namespace (both names are reserved from fs_game). Independent of fs_game and
/// fs_homepath.
pub fn dinurdojk_directory(base: &Path) -> PathBuf {
    dinurdojk_directory_for(base, &configured_filesystem_roots(base))
}

/// Client-owned directory name.
pub const DINURDOJK_DIRECTORY: &str = "DinurdoJK";

/// [`dinurdojk_directory`] for roots that are not installed yet (early startup).
pub fn dinurdojk_directory_for(base: &Path, _roots: &FilesystemRoots) -> PathBuf {
    client_install_directory(base, _roots).join(DINURDOJK_DIRECTORY)
}

/// Client resource layer; allows PK3 and loose assets without indexing cache/.
pub fn dinurdojk_shared_directory(base: &Path, roots: &FilesystemRoots) -> PathBuf {
    dinurdojk_directory_for(base, roots).join("shared")
}

pub(crate) fn is_package_only_dir(_dir: &Path) -> bool { false }

/// `<install>/DinurdoJK/cache`: everything regenerable (menu scene, shader and
/// pipeline caches, bakes, server lists).
pub fn dinurdojk_cache_directory(base: &Path) -> PathBuf {
    dinurdojk_directory(base).join("cache")
}

/// [`dinurdojk_directory`] for the filesystem installed by the client, for
/// worker code that was never handed `base`.
pub fn installed_dinurdojk_directory() -> Option<PathBuf> {
    let base = FILESYSTEM_ROOTS.get()?.read().ok()?.as_ref()?.base.clone();
    Some(dinurdojk_directory(&base))
}

/// `<install>/DinurdoJK/cache` for roots that are not installed yet.
fn dinurdojk_cache_directory_for(base: &Path, roots: &FilesystemRoots) -> PathBuf {
    dinurdojk_directory_for(base, roots).join("cache")
}

/// JK2 stock base directory beneath fs_jk2basepath (None when it is unset).
pub fn jk2_base_directory(base: &Path, roots: &FilesystemRoots) -> Option<PathBuf> {
    jk2_root_directory(base, roots).map(|root| root.join("base"))
}

/// Require retail assets across the *combined* local and JK2 CD base layers.
/// A partial local install may be completed by the optional retail fallback.
/// No JKA directory is eligible, even if it contains the same PK3 filenames.
/// JK2 needs fs_jk2basepath: while it is unset everything counts as missing.
pub fn missing_jk2_stock_archive(base: &Path, roots: &FilesystemRoots, version: u8) -> Option<&'static str> {
    let required: &[&str] = if version == 2 {
        &["assets0.pk3", "assets1.pk3"]
    } else {
        &["assets0.pk3", "assets1.pk3", "assets2.pk3", "assets5.pk3"]
    };
    let Some(jk2_base) = jk2_base_directory(base, roots) else { return required.first().copied() };
    let mut dirs = Vec::new();
    if let Some(home) = game_home_root(roots, true) {
        add_unique_directory(&mut dirs, home.join("base"));
    }
    add_unique_directory(&mut dirs, jk2_base);
    if let Some(cd) = &roots.jk2cdpath {
        add_unique_directory(&mut dirs, cd.join("base"));
    }
    required.iter().copied().find(|name| !dirs.iter().any(|dir| dir.join(name).is_file()))
}

fn add_unique_directory(dirs: &mut Vec<PathBuf>, path: PathBuf) {
    if !dirs.iter().any(|existing| existing == &path) { dirs.push(path); }
}

fn add_game_layer(dirs: &mut Vec<PathBuf>, local: Option<&Path>, home: Option<&Path>, game: &std::ffi::OsStr) {
    if let Some(home) = home {
        add_unique_directory(dirs, home.join(game));
    }
    if let Some(local) = local { add_unique_directory(dirs, local.join(game)); }
}

/// One game's own content, in homepath first then installation root. Used by
/// demo browser selections that must not inherit unrelated mods or base demos.
pub fn filesystem_game_layer_dirs(base: &Path, game: Option<&Path>, roots: &FilesystemRoots) -> Vec<PathBuf> {
    let jk2 = roots.active_jk2.is_some();
    let root = if jk2 { jk2_root_directory(base, roots) }
        else { Some(base.parent().unwrap_or(base).to_path_buf()) };
    let home = game_home_root(roots, jk2);
    let name = game.and_then(Path::file_name).unwrap_or_else(|| std::ffi::OsStr::new("base"));
    let mut dirs = Vec::new();
    add_game_layer(&mut dirs, root.as_deref(), home.as_deref(), name);
    dirs
}

/// Resolve the per-game forcegame read/write override inside that game's
/// installation root (not homepath). JK2 and JKA never share override folders.
pub fn filesystem_forcegame_directory(base: &Path, roots: &FilesystemRoots, jk2: bool) -> Option<PathBuf> {
    let name = if jk2 { roots.jk2forcegame.as_ref() } else { roots.forcegame.as_ref() }?;
    let root = if jk2 { jk2_root_directory(base, roots) }
        else { Some(base.parent().unwrap_or(base).to_path_buf()) }?;
    Some(root.join(name))
}

/// Mount order, highest first: active game's forcegame (if set),
/// DinurdoJK/shared, active game mod, local base, CD base. forcegame is a
/// writable override, not an fs_game selection: server-selected mod names
/// and downloaded PK3 destinations stay unchanged. CD roots are read-only.
/// JK2 and JKA remain isolated.
pub fn filesystem_search_dirs(base: &Path, game: Option<&Path>, roots: &FilesystemRoots) -> Vec<PathBuf> {
    let jk2 = roots.active_jk2.is_some();
    let root = if jk2 { jk2_root_directory(base, roots) }
        else { Some(base.parent().unwrap_or(base).to_path_buf()) };
    let home = game_home_root(roots, jk2);
    let mut dirs = Vec::new();
    if let Some(forced) = filesystem_forcegame_directory(base, roots, jk2) {
        add_unique_directory(&mut dirs, forced);
    }
    add_unique_directory(&mut dirs, dinurdojk_shared_directory(base, roots));
    if let Some(name) = game.and_then(Path::file_name) {
        if !name.to_string_lossy().eq_ignore_ascii_case("base") {
            add_game_layer(&mut dirs, root.as_deref(), home.as_deref(), name);
        }
    }
    add_game_layer(&mut dirs, root.as_deref(), home.as_deref(), std::ffi::OsStr::new("base"));
    let cd = if jk2 { &roots.jk2cdpath } else { &roots.cdpath };
    if let Some(cd) = cd { add_unique_directory(&mut dirs, cd.join("base")); }
    dirs
}

/// Indexed reusable JKA/OpenJK-style asset search path.
///
/// All `.pk3`/`.pk4` files, Rend2 `cubemaps.zip`, and loose files beneath each
/// game directory are visible through one package-relative namespace. PK4 is the
/// same ZIP format as PK3 but is ignored by vanilla jamp.exe. Search directories
/// are passed from highest to lowest priority. Within each directory, packages
/// retain the existing reverse-alphabetical order before loose files.

/// Opaque identity of one built VFS index; see [`AssetSearchPath::index_token`].
/// Weak, so a cached token never keeps a replaced index (and the idle archive
/// handles that lock its PK3 files) alive; it still pins the allocation, so the
/// address cannot be reused by a newer index.
#[derive(Clone)]
pub struct VfsIndexToken(std::sync::Weak<VfsIndex>);

impl PartialEq for VfsIndexToken {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Weak::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for VfsIndexToken {}

/// Source information from the indexed virtual filesystem, without reading file bytes.
#[derive(Debug, Clone)]
pub struct AssetProviderInfo {
    pub source: PathBuf,
    pub archive: bool,
    pub selected: bool,
}

pub struct AssetSearchPath {
    /// Captured when opened, so readers retain game identity across transitions.
    jk2_version: Option<u8>,
    shared: Arc<VfsIndex>,
    /// Per-instance archive handles, opened lazily on the first read from each
    /// archive (a `ZipArchive` is not shareable and needs `&mut` to read). The
    /// instance that built the index starts with its handles already open.
    archives: Vec<Option<zip::ZipArchive<File>>>,
    /// Normal JKA/OpenJK VFS behavior allows later/higher-priority packages to
    /// shadow stock assets. When false, ordinary reads prefer the stock
    /// assets0..assets3 provider whenever the qpath exists there. Explicit
    /// material-source reads intentionally bypass this protection.
    allow_asset_overrides: bool,
    /// "Only for PBR" policy: with ordinary overrides off, a retail qpath may
    /// still be replaced when the replacing provider also ships PBR maps for it.
    /// The caller decides what counts as PBR (see `Textures::decode`).
    pbr_asset_overrides: bool,
}

impl AssetSearchPath {
    /// Open a base game directory (normally `GameData/base`).
    pub fn open(base: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        Self::open_search_dirs([base])
    }

    /// Open an optional active mod/game directory above base priority.
    pub fn open_game(base: &Path, game: Option<&Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let roots = configured_filesystem_roots(base);
        Self::open_search_dirs_for_game(filesystem_search_dirs(base, game, &roots), roots.active_jk2)
    }

    /// [`Self::open_game`] for a specific asset game (`None` = JKA, `Some(2|4)`
    /// = JK2 1.02/1.04) without installing it: menu browsers can list another
    /// game's files while the process-wide filesystem stays as it is.
    pub fn open_game_as(base: &Path, game: Option<&Path>, jk2: Option<u8>) -> Result<Self, Box<dyn std::error::Error>> {
        let mut roots = configured_filesystem_roots(base);
        if roots.active_jk2 != jk2 {
            roots.active_jk2 = jk2;
            roots.jk2_pure = None;
        }
        Self::open_search_dirs_for_game(filesystem_search_dirs(base, game, &roots), jk2)
    }

    /// Open the search directories (highest priority first).
    ///
    /// The namespace index is shared process-wide: opening the same directories
    /// again is nearly free while no PK3 or directory beneath them has changed
    /// (see [`shared_index`]), so callers can keep opening short-lived views.
    pub fn open_search_dirs<I, P>(dirs: I) -> Result<Self, Box<dyn std::error::Error>>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let jk2_version = package_policy().read().unwrap_or_else(PoisonError::into_inner).jk2_version;
        Self::open_search_dirs_for_game(dirs, jk2_version)
    }

    fn open_search_dirs_for_game<I, P>(dirs: I, jk2_version: Option<u8>) -> Result<Self, Box<dyn Error>>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let dirs = dirs
            .into_iter()
            .map(|dir| dir.as_ref().to_path_buf())
            .collect::<Vec<_>>();
        let (shared, archives) = shared_index(&dirs, jk2_version)?;
        Ok(Self::from_shared(shared, archives))
    }

    fn from_shared(
        shared: Arc<VfsIndex>,
        archives: Option<Vec<Option<zip::ZipArchive<File>>>>,
    ) -> Self {
        let archives = archives
            .unwrap_or_else(|| (0..shared.archive_paths.len()).map(|_| None).collect());
        Self {
            jk2_version: shared.jk2_version,
            shared,
            archives,
            allow_asset_overrides: true,
            pbr_asset_overrides: false,
        }
    }

    /// A second reader over the same index, for another thread. It costs an
    /// `Arc` clone: no directory scan, and archive handles open lazily (reusing
    /// idle ones) on its first read from each archive.
    pub fn fork(&self) -> Self {
        let mut fork = Self::from_shared(Arc::clone(&self.shared), None);
        fork.jk2_version = self.jk2_version;
        fork.allow_asset_overrides = self.allow_asset_overrides;
        fork.pbr_asset_overrides = self.pbr_asset_overrides;
        fork
    }

    /// Open a handle on every retail assets0..assets3 archive now. Dropping this
    /// reader parks the handles in the shared idle pool, so later readers (for
    /// example parallel texture loads) skip the central-directory parse.
    pub fn warm_stock_archives(&mut self) {
        for index in 0..self.archives.len() {
            if self.shared.archive_stock[index] {
                let _ = self.archive_handle(index);
            }
        }
    }

    /// Directories this search path was opened from, highest priority first.
    pub fn search_dirs(&self) -> &[PathBuf] {
        &self.shared.search_dirs
    }

    pub fn jk2_version(&self) -> Option<u8> { self.jk2_version }
    pub fn jk2_pure_policy(&self) -> Option<&Arc<crate::jk2_pure::Jk2PurePolicy>> { self.shared.jk2_pure.as_ref() }

    /// Re-scan the same game directories and re-open every mounted archive.
    ///
    /// Ordinary loose-file reads already reopen their physical file, so this is
    /// only needed when the VFS namespace itself may have changed: new/deleted
    /// loose files, or added/replaced PK3/ZIP packages. Existing callers keep
    /// their `AssetSearchPath` allocation while its indexed view is swapped
    /// atomically after the replacement view opens successfully. The shared
    /// index is revalidated against the filesystem, so a refresh with nothing
    /// changed on disk does not re-read any archive.
    pub fn refresh(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (shared, archives) = shared_index(&self.shared.search_dirs, self.jk2_version)?;
        let allow_asset_overrides = self.allow_asset_overrides;
        let pbr_asset_overrides = self.pbr_asset_overrides;
        let jk2_version = self.jk2_version;
        *self = Self::from_shared(shared, archives);
        self.jk2_version = jk2_version;
        self.allow_asset_overrides = allow_asset_overrides;
        self.pbr_asset_overrides = pbr_asset_overrides;
        Ok(())
    }

    /// Identity of the shared namespace index this view reads. Two views give
    /// equal tokens only while nothing beneath their search directories (or
    /// the package policy) has changed, so results derived purely from the VFS
    /// can be cached against it.
    pub fn index_token(&self) -> VfsIndexToken {
        VfsIndexToken(Arc::downgrade(&self.shared))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.shared.entries.iter().map(|entry| entry.key.as_str())
    }

    /// TaystJK FS_ListFiles-style listing of the active virtual namespace.
    /// PK3 entries can include nested paths, while loose files are listed only
    /// directly beneath the requested directory. The existing index provides
    /// case-insensitive deduplication and enforces the current mount policy.
    pub fn list_directory(&self, directory: &str, extension: &str) -> Result<Vec<String>, Box<dyn Error>> {
        // Accept a quoted empty directory for the VFS root and the customary
        // trailing slash. Never resolve a user-supplied path on the host FS.
        let directory = normalize_asset_name(directory);
        let path_depth = directory.bytes().filter(|&b| b == b'/').count();
        let directory = directory.trim_end_matches('/');
        if !directory.is_empty() {
            validate_asset_name(directory)?;
        }
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        let extension = extension.to_ascii_lowercase();
        let mut files = std::collections::BTreeSet::new();
        // The indexed loose-file scanner excludes package containers. At the
        // VFS root, also expose the names of the currently mounted packages.
        if directory.is_empty() && extension != "/" {
            for path in &self.shared.archive_paths {
                if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                    let name = name.to_ascii_lowercase();
                    if name.ends_with(&extension) {
                        files.insert(name);
                    }
                }
            }
        }
        let entries = &self.shared.entries;
        let start = entries.partition_point(|entry| entry.key.as_str() < prefix.as_str());
        for entry in &entries[start..] {
            let Some(relative) = entry.key.strip_prefix(&prefix) else { break };
            if relative.is_empty() || validate_asset_name(entry.key.trim_end_matches('/')).is_err() {
                continue;
            }
            let has_loose = entry.providers().any(|provider| matches!(provider, Provider::Loose { .. }));
            // Sys_ListFiles uses '/' as a directory-only request. Loose
            // directories are represented by their descendant files in VFS.
            if extension == "/" && has_loose {
                if let Some((child, _)) = relative.split_once('/') {
                    files.insert(child.to_owned());
                }
            }
            if !entry.key.ends_with(&extension) {
                continue;
            }
            let depth = entry.key.bytes().filter(|&b| b == b'/').count();
            let from_archive = depth <= path_depth + 2
                && entry.providers().any(|provider| matches!(provider, Provider::Archive { .. }));
            let from_loose = !relative.contains('/') && has_loose;
            if from_archive || from_loose {
                files.insert(relative.to_owned());
            }
        }
        // FS_AddFileToList reserves the last slot for its null terminator.
        Ok(files.into_iter().take(4095).collect())
    }

    /// Locate a stored member without loading its payload. Nested archives use
    /// this to seek directly into the package through the same VFS priority.
    pub fn stored_location(&mut self, name: &str) -> Result<Option<(PathBuf, Option<(u64,u64)>)>, Box<dyn Error>> {
        validate_asset_name(name)?;
        let Some(provider)=self.provider_for_ordinary_read(&normalize_asset_name(name)) else { return Ok(None) };
        match provider {
            Provider::Loose { path } => Ok(Some((path,None))),
            Provider::Archive { archive, entry } => {
                let path=self.shared.archive_paths[archive].clone();
                if let Some(pure) = &self.shared.jk2_pure { pure.record_read(&path, name); }
                let file=self.archive_handle(archive)?.by_index(entry)?;
                if normalize_asset_name(file.name()) != normalize_asset_name(name) { return Err("package changed since indexing".into()) }
                if file.compression()!=zip::CompressionMethod::Stored { return Err(format!("{name}: nested bundles must use ZIP Store").into()) }
                Ok(Some((path,Some((file.data_start().ok_or("package member has no offset")?,file.size())))))
            }
        }
    }

    /// Fast indexed existence check for an exact virtual qpath. This mirrors
    /// BG_FileExists-style lookups without opening the asset.
    pub fn contains_qpath(&self, name: &str) -> bool {
        validate_asset_name(name).is_ok() && {
            let key = normalize_asset_name(name);
            self.shared.find(&key).is_some()
                || (self.downloaded_may_supply(&key) && crate::downloaded::contains(&key))
        }
    }

    /// [`Self::contains_qpath`] without the downloaded model layer.
    pub fn contains_installed(&self, name: &str) -> bool {
        validate_asset_name(name).is_ok()
            && self.shared.find(&normalize_asset_name(name)).is_some()
    }

    /// Whether the downloaded model layer may answer for a qpath the search path
    /// lacks. An installed image or sound of the same name in another format
    /// still wins, because the game finds those by name.
    fn downloaded_may_supply(&self, key: &str) -> bool {
        if self.jk2_version.is_some() || self.shared.jk2_pure.is_some() {
            return false;
        }
        let Some((stem, extension)) = key.rsplit_once('.') else { return true };
        let family: &[&str] = match extension {
            "tga" | "jpg" | "jpeg" | "png" => &["tga", "jpg", "jpeg", "png"],
            "wav" | "mp3" => &["wav", "mp3"],
            _ => return true,
        };
        !family.iter().any(|extension| self.shared.find(&format!("{stem}.{extension}")).is_some())
    }

    /// Read-only trace probe: physical provider indexed for this exact qpath.
    /// `stock_only` models the first pass of texture loading when asset
    /// overrides are disabled. The normal pass honors the usual VFS policy.
    /// Existence in the index does NOT mean reading or decoding will succeed.
    pub fn indexed_provider_path(&self, name: &str, stock_only: bool) -> Option<&Path> {
        validate_asset_name(name).ok()?;
        let entry = self.shared.find(&normalize_asset_name(name))?;
        let provider = if self.shared.jk2_pure.is_some() {
            &entry.first
        } else if stock_only {
            entry.providers().find(|provider| self.provider_is_stock(provider))?
        } else if !self.allow_asset_overrides {
            entry
                .providers()
                .find(|provider| self.provider_is_stock(provider))
                .unwrap_or(&entry.first)
        } else {
            &entry.first
        };
        match provider {
            Provider::Archive { archive, .. } => Some(self.shared.archive_paths[*archive].as_path()),
            Provider::Loose { path } => Some(path.as_path()),
        }
    }

    /// Every indexed provider for a qpath in virtual filesystem priority order.
    /// Unlike reading a file, this only consults the shared PK3/loose index.
    /// The first entry is the ordinary winner when overrides are enabled.
    pub fn indexed_providers(&self, name: &str) -> Vec<AssetProviderInfo> {
        if validate_asset_name(name).is_err() { return Vec::new(); }
        let Some(entry) = self.shared.find(&normalize_asset_name(name)) else {
            return Vec::new();
        };
        let selected = self.provider_for_ordinary_read(&entry.key);
        entry.providers().map(|provider| {
            let (source, archive) = match provider {
                Provider::Archive { archive, .. } => (self.shared.archive_paths[*archive].clone(), true),
                Provider::Loose { path } => (path.clone(), false),
            };
            AssetProviderInfo {
                source,
                archive,
                selected: selected.as_ref().is_some_and(|winner| match (winner, provider) {
                    (Provider::Archive { archive: a, entry: b }, Provider::Archive { archive: c, entry: d }) => a == c && b == d,
                    (Provider::Loose { path: a }, Provider::Loose { path: b }) => a == b,
                    _ => false,
                }),
            }
        }).collect()
    }

    /// Physical loose file selected by ordinary asset lookup, when the winning
    /// provider is editable on disk. Packaged assets return `None`.
    pub fn loose_file_path(&self, name: &str) -> Option<PathBuf> {
        validate_asset_name(name).ok()?;
        match self.provider_for_ordinary_read(&normalize_asset_name(name))? {
            Provider::Loose { path } => Some(path),
            Provider::Archive { .. } => None,
        }
    }

    /// Control whether ordinary VFS reads may shadow qpaths present in the
    /// retail JKA `assets0.pk3` through `assets3.pk3` archives. This does not
    /// affect [`Self::read_from_source`], because an active material explicitly
    /// requesting a dependency from its own provider is not a global override.
    pub fn set_allow_asset_overrides(&mut self, allow: bool) {
        self.allow_asset_overrides = allow;
    }

    pub fn asset_overrides_allowed(&self) -> bool {
        self.shared.jk2_pure.is_some() || self.allow_asset_overrides
    }

    /// Enable the "only for PBR" exemption. Meaningful only while ordinary
    /// overrides are off; the caller also gates it on r_pbr.
    pub fn set_pbr_asset_overrides(&mut self, allow: bool) {
        self.pbr_asset_overrides = allow;
    }

    pub fn pbr_asset_overrides_allowed(&self) -> bool {
        self.shared.jk2_pure.is_none() && !self.allow_asset_overrides && self.pbr_asset_overrides
    }

    /// Provider that wins this exact qpath when retail protection is ignored,
    /// and whether it is a retail assets0..assets3 archive.
    pub fn unprotected_provider(&self, name: &str) -> Option<(&Path, bool)> {
        validate_asset_name(name).ok()?;
        let entry = self.shared.find(&normalize_asset_name(name))?;
        let provider = &entry.first;
        let path = match provider {
            Provider::Archive { archive, .. } => self.shared.archive_paths[*archive].as_path(),
            Provider::Loose { path } => path.as_path(),
        };
        Some((path, self.provider_is_stock(provider)))
    }

    /// Read only from a retail assets0..assets3 provider for this exact qpath.
    /// Texture loaders use this before extension fallbacks so an addon `foo.jpg`
    /// cannot shadow a retail `foo.tga` when overrides are disabled.
    pub fn read_stock(
        &mut self,
        name: &str,
        limit: usize,
    ) -> Result<Option<Asset>, Box<dyn std::error::Error>> {
        validate_asset_name(name)?;
        let provider = self.stock_provider(&normalize_asset_name(name));
        let Some(provider) = provider else {
            return Ok(None);
        };
        self.read_provider(name, limit, provider).map(Some)
    }

    pub fn read(
        &mut self,
        name: &str,
        limit: usize,
    ) -> Result<Option<Asset>, Box<dyn std::error::Error>> {
        validate_asset_name(name)?;
        let key = normalize_asset_name(name);
        let Some(provider) = self.provider_for_ordinary_read(&key) else {
            if !self.downloaded_may_supply(&key) {
                return Ok(None);
            }
            return Ok(crate::downloaded::read(&key, limit)?.map(|(bytes, source)| Asset { bytes, source }));
        };
        self.read_provider(name, limit, provider).map(Some)
    }

    /// Read only a file's prefix through the ordinary VFS provider policy.
    /// Useful for catalog metadata: large animation payloads remain on disk.
    pub fn read_prefix(&mut self,name:&str,limit:usize)->Result<Option<Asset>,Box<dyn Error>> {
        validate_asset_name(name)?;
        let Some(provider)=self.provider_for_ordinary_read(&normalize_asset_name(name)) else {return Ok(None);};
        let (bytes,source)=match provider {
            Provider::Archive {archive,entry}=>{
                let source=self.shared.archive_paths[archive].clone();
                let file=self.archive_handle(archive)?.by_index(entry)?;
                if normalize_asset_name(file.name())!=normalize_asset_name(name) {return Err("archive entry changed since indexing".into());}
                let mut bytes=Vec::new();file.take(limit as u64).read_to_end(&mut bytes)?;(bytes,source)
            }
            Provider::Loose {path}=>{
                let mut bytes=Vec::new();File::open(&path)?.take(limit as u64).read_to_end(&mut bytes)?;(bytes,path)
            }
        };
        if let Some(pure) = &self.shared.jk2_pure {
            if pure.allows_package(&source) { pure.record_read(&source, name); }
        }
        Ok(Some(Asset {bytes,source}))
    }

    fn stock_provider(&self, key: &str) -> Option<Provider> {
        // A server's pure namespace owns precedence, including the renderer's
        // optional stock-first texture pass. Every indexed provider is allowed.
        if self.shared.jk2_pure.is_some() { return self.shared.find(key).map(|e| e.first.clone()); }
        self.shared
            .find(key)?
            .providers()
            .find(|provider| self.provider_is_stock(provider))
            .cloned()
    }

    /// Whether an ordinary read of `name` picks the same file with asset
    /// overrides allowed and disallowed (no addon shadows a retail copy).
    pub fn ordinary_read_ignores_overrides(&self, name: &str) -> bool {
        let key = normalize_asset_name(name);
        let Some(entry) = self.shared.find(&key) else { return true };
        let Some(stock) = self.stock_provider(&key) else { return true };
        match (&stock, &entry.first) {
            (Provider::Archive { archive: a, entry: e }, Provider::Archive { archive: b, entry: f }) => a == b && e == f,
            (Provider::Loose { path: a }, Provider::Loose { path: b }) => a == b,
            _ => false,
        }
    }

    fn provider_for_ordinary_read(&self, key: &str) -> Option<Provider> {
        if self.shared.jk2_pure.is_none() && !self.allow_asset_overrides {
            if let Some(stock) = self.stock_provider(key) {
                return Some(stock);
            }
        }
        self.shared.find(key).map(|entry| entry.first.clone())
    }

    fn provider_is_stock(&self, provider: &Provider) -> bool {
        match provider {
            Provider::Archive { archive, .. } => self.shared.archive_stock[*archive],
            Provider::Loose { .. } => false,
        }
    }

    /// Read this exact qpath from the same physical provider that supplied a
    /// material definition. This is used by active Rend2 `.mtr` materials so
    /// their base/normal/RMO/etc. images stay bound to the material package
    /// instead of being accidentally sourced from another VFS override.
    pub fn read_from_source(
        &mut self,
        name: &str,
        limit: usize,
        source: &Path,
    ) -> Result<Option<Asset>, Box<dyn std::error::Error>> {
        validate_asset_name(name)?;
        let provider = self
            .shared
            .find(&normalize_asset_name(name))
            .and_then(|entry| {
                entry
                    .providers()
                    .find(|provider| self.provider_matches_source(provider, source))
            })
            .cloned();
        match provider {
            Some(provider) => self.read_provider(name, limit, provider).map(Some),
            None => Ok(None),
        }
    }

    fn provider_matches_source(&self, provider: &Provider, source: &Path) -> bool {
        match provider {
            Provider::Archive { archive, .. } => self.shared.archive_paths[*archive].as_path() == source,
            Provider::Loose { path } => path.as_path() == source,
        }
    }

    /// The open handle for archive `index`, opening it on first use.
    fn archive_handle(
        &mut self,
        index: usize,
    ) -> Result<&mut zip::ZipArchive<File>, Box<dyn std::error::Error>> {
        if self.archives[index].is_none() {
            let idle = self.shared.idle_archives[index]
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop();
            let archive = match idle {
                Some(archive) => archive,
                None => {
                    let path = &self.shared.archive_paths[index];
                    let opened = std::time::Instant::now();
                    let file = File::open(path)?;
                    if archive_identity(&file)? != self.shared.archive_identity[index] {
                        return Err(
                            format!("{} changed on disk since it was indexed", path.display()).into(),
                        );
                    }
                    let archive = with_archive_metadata(
                        file,
                        Arc::clone(&self.shared.archive_metadata[index]),
                    );
                    ARCHIVE_OPENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    ARCHIVE_OPEN_MICROS
                        .fetch_add(opened.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                    if archive.len() != self.shared.archive_lens[index] {
                        return Err(
                            format!("{} changed on disk since it was indexed", path.display()).into(),
                        );
                    }
                    archive
                }
            };
            self.archives[index] = Some(archive);
        }
        Ok(self.archives[index].as_mut().expect("archive handle just opened"))
    }

    fn read_provider(
        &mut self,
        name: &str,
        limit: usize,
        provider: Provider,
    ) -> Result<Asset, Box<dyn std::error::Error>> {
        match provider {
            Provider::Archive { archive, entry } => {
                // Clone the Arc so the paths stay readable while `file` holds
                // the mutable borrow of the archive handle.
                let shared = Arc::clone(&self.shared);
                let handle = self.archive_handle(archive)?;
                let mut file = handle.by_index(entry)?;
                if normalize_asset_name(file.name()) != normalize_asset_name(name) {
                    return Err(format!(
                        "{name}: {} changed on disk since it was indexed",
                        shared.archive_paths[archive].display()
                    )
                    .into());
                }
                let declared = file.size();
                if declared > limit as u64 {
                    return Err(format!("{name} exceeds asset size limit").into());
                }
                // Declared size is checked against `limit` above; one allocation
                // instead of read_to_end's doubling growth and copies.
                let mut bytes = Vec::with_capacity(declared as usize + 1);
                let read_result = (&mut file).take(limit as u64 + 1).read_to_end(&mut bytes);
                // Release the first ZipFile before reopening the same entry on
                // the same archive handle. Ordinary reads keep CRC validation.
                drop(file);
                let ignored_crc = match read_result {
                    Ok(_) => false,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::InvalidData
                            && error.to_string() == "Invalid checksum" =>
                    {
                        // zip 8.6.0 rejects mismatched ZIP CRCs at the end of
                        // an otherwise successful read. TaystJK/MiniZip keeps
                        // those decompressed bytes. Retry only this specific
                        // error without CRC validation; decompression errors
                        // and expanded-size checks still fail as normal.
                        bytes.clear();
                        let mut retry = handle.by_index_with_options(
                            entry,
                            zip::read::ZipReadOptions::new().ignore_crc32(true),
                        )?;
                        (&mut retry).take(limit as u64 + 1).read_to_end(&mut bytes)?;
                        true
                    }
                    Err(error) => return Err(error.into()),
                };
                if bytes.len() > limit || bytes.len() as u64 != declared {
                    return Err("invalid expanded asset size".into());
                }
                if ignored_crc {
                    log::warn!(
                        "PK3 CRC mismatch ignored: {name} in {} (decompression and size OK)",
                        shared.archive_paths[archive].display()
                    );
                }
                if let Some(pure) = &shared.jk2_pure { pure.record_read(&shared.archive_paths[archive], name); }
                Ok(Asset {
                    bytes,
                    source: shared.archive_paths[archive].clone(),
                })
            }
            Provider::Loose { path } => {
                let metadata = fs::metadata(&path)?;
                if metadata.len() > limit as u64 {
                    return Err(format!("{name} exceeds asset size limit").into());
                }
                let mut file = File::open(&path)?;
                let mut bytes = Vec::new();
                (&mut file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
                if bytes.len() > limit || bytes.len() as u64 != metadata.len() {
                    return Err("invalid loose asset size".into());
                }
                Ok(Asset {
                    bytes,
                    source: path,
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Index construction and the process-wide index cache
// ---------------------------------------------------------------------------

type ArchiveHandles = Vec<Option<zip::ZipArchive<File>>>;

/// A directory whose newest timestamp is younger than this cannot be trusted as
/// "unchanged": a modification in the same timestamp tick would not move the
/// fingerprint. Such an index is rebuilt on its next open instead of reused.
const RACY_WINDOW: Duration = Duration::from_secs(3);

/// One thing to mount, listed in priority order (highest first): each search
/// directory contributes its PK3/PK4 packages (later-sorting names first),
/// then its
/// loose files.
enum Source {
    Archive { path: PathBuf, size: u64, jk2_version: Option<u8> },
    Loose(PathBuf, Option<Arc<crate::jk2_pure::Jk2PurePolicy>>),
}

enum Scanned {
    /// The opened archive and its `(normalized key, zip entry number)` pairs,
    /// sorted by key.
    Archive(zip::ZipArchive<File>, Vec<(String, usize)>, ArchiveIdentity),
    /// `(normalized key, path)` pairs, sorted by key.
    Loose(Vec<(String, PathBuf)>),
}

fn plan_sources(dirs: &[PathBuf], pure: &Option<Arc<crate::jk2_pure::Jk2PurePolicy>>, jk2_version: Option<u8>) -> Result<Vec<Source>, Box<dyn Error>> {
    // One consistent mount policy for this index build, even when the menu
    // applies a change while a background map worker is indexing packages.
    let (disabled, referenced) = {
        let state = package_policy().read().unwrap_or_else(PoisonError::into_inner);
        (state.disabled.clone(), Arc::clone(&state.server_referenced))
    };
    let mut sources = Vec::new();
    for dir in dirs {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let mut packages = Vec::new();
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_file() && is_archive_package(&path)
                && (is_stock_asset_archive(&path) || !disabled.contains(&path))
                && pure.as_ref().is_none_or(|policy| policy.allows_package(&path)) {
                if is_server_download(&path)
                    && (referenced.is_empty()
                        || !crate::pak_checksum::pk3_checksum(&path)
                            .is_ok_and(|checksum| referenced.contains(&checksum)))
                {
                    continue;
                }
                let size = entry.metadata().map_or(0, |metadata| metadata.len());
                packages.push((path, size));
            }
        }
        packages.sort_by(|a, b| compare_package_mount_priority(&a.0, &b.0));
        sources.extend(
            packages
                .into_iter()
                .map(|(path, size)| Source::Archive { path, size, jk2_version }),
        );
        // JKA's normal search path checks the loose directory after that game
        // directory's PK3s, but before falling through to the lower-priority
        // base game. Indexing the directory here gives every asset class the
        // same behavior without renderer-specific filesystem fallbacks.
        if !is_package_only_dir(dir) {
            sources.push(Source::Loose(dir.clone(), pure.clone()));
        }
    }
    Ok(sources)
}

fn scan_source(source: &Source) -> Result<Scanned, String> {
    match source {
        Source::Archive { path, jk2_version, .. } => {
            let (mut archive, identity) = open_shared_archive(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let mut keys = Vec::with_capacity(archive.len());
            for index in 0..archive.len() {
                let name = archive
                    .name_for_index(index)
                    .ok_or_else(|| format!("{}: unreadable entry {index}", path.display()))?;
                let key = normalize_asset_name(name);
                keys.push((key, index));
            }
            keys.sort_by(|a, b| a.0.cmp(&b.0));
            if let Some(pair) = keys.windows(2).find(|pair| pair[0].0 == pair[1].0) {
                let name = archive.name_for_index(pair[1].1).unwrap_or(&pair[1].0);
                return Err(format!(
                    "ambiguous case-insensitive entry {name} in {}",
                    path.display()
                ));
            }
            if let Some(version) = jk2_version {
                let mut info = Vec::new();
                if let Ok(slot) = keys.binary_search_by(|(key, _)| key.as_str().cmp("mv.info")) {
                    archive.by_index(keys[slot].1)
                        .map_err(|error| format!("{}: {error}", path.display()))?
                        .take(127).read_to_end(&mut info)
                        .map_err(|error| format!("{}: {error}", path.display()))?;
                }
                let compatibility = jk2_compatibility::PackageCompatibility::new(path, *version, &info);
                keys.retain(|(key, _)| compatibility.allows(key));
            }
            Ok(Scanned::Archive(archive, keys, identity))
        }
        Source::Loose(root, pure) => {
            let mut files = Vec::<(String, PathBuf)>::new();
            collect_loose_files(root, root, &mut files).map_err(|error| error.to_string())?;
            if let Some(pure) = pure { files.retain(|(key, _)| pure.allows_loose(key)); }
            files.sort_by(|a, b| a.0.cmp(&b.0));
            if let Some(pair) = files.windows(2).find(|pair| pair[0].0 == pair[1].0) {
                return Err(format!(
                    "ambiguous case-insensitive loose asset {} under {}",
                    pair[1].0,
                    root.display()
                ));
            }
            Ok(Scanned::Loose(files))
        }
    }
}

/// Scan every source, in parallel, returning results in `sources` order. The
/// biggest archives start first so the slowest central directory is not left
/// to the end.
fn scan_sources(sources: &[Source]) -> Vec<Result<Scanned, String>> {
    let count = sources.len();
    let workers = std::thread::available_parallelism()
        .map_or(4, |parallelism| parallelism.get())
        .min(8)
        .min(count);
    if workers <= 1 {
        return sources.iter().map(scan_source).collect();
    }
    let mut order = (0..count).collect::<Vec<_>>();
    order.sort_by_key(|&index| match &sources[index] {
        Source::Loose(..) => std::cmp::Reverse(u64::MAX),
        Source::Archive { size, .. } => std::cmp::Reverse(*size),
    });
    let next = AtomicUsize::new(0);
    let results = (0..count).map(|_| Mutex::new(None)).collect::<Vec<_>>();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            std::thread::Builder::new().name("jka-pk3-index".into()).spawn_scoped(scope, || loop {
                let slot = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&index) = order.get(slot) else {
                    break;
                };
                let scanned = scan_source(&sources[index]);
                *results[index].lock().unwrap_or_else(PoisonError::into_inner) = Some(scanned);
            }).expect("spawn named worker");
        }
    });
    results
        .into_iter()
        .map(|slot| {
            slot.into_inner()
                .unwrap_or_else(PoisonError::into_inner)
                .unwrap_or_else(|| Err("asset scan worker did not finish".to_owned()))
        })
        .collect()
}

fn build_index(dirs: &[PathBuf], jk2_version: Option<u8>) -> Result<(VfsIndex, ArchiveHandles), Box<dyn Error>> {
    let pure = package_policy().read().unwrap_or_else(PoisonError::into_inner).jk2_pure.clone()
        .filter(|pure| pure.directories == dirs && Some(pure.version) == jk2_version);
    build_index_for_game(dirs, pure, jk2_version)
}

#[cfg(test)]
fn build_index_with_pure(dirs: &[PathBuf], pure: Option<Arc<crate::jk2_pure::Jk2PurePolicy>>) -> Result<(VfsIndex, ArchiveHandles), Box<dyn Error>> {
    let jk2_version = pure.as_ref().map(|policy| policy.version);
    build_index_for_game(dirs, pure, jk2_version)
}

fn build_index_for_game(dirs: &[PathBuf], pure: Option<Arc<crate::jk2_pure::Jk2PurePolicy>>, jk2_version: Option<u8>) -> Result<(VfsIndex, ArchiveHandles), Box<dyn Error>> {
    let sources = plan_sources(dirs, &pure, jk2_version)?;
    let scans = scan_sources(&sources);

    let total = scans
        .iter()
        .map(|scan| match scan {
            Ok(Scanned::Archive(_, keys, _)) => keys.len(),
            Ok(Scanned::Loose(files)) => files.len(),
            Err(_) => 0,
        })
        .sum();
    let mut archive_paths = Vec::new();
    let mut archive_lens = Vec::new();
    let mut archive_identity = Vec::new();
    let mut archive_metadata = Vec::new();
    let mut handles = ArchiveHandles::new();
    let mut flat = Vec::<(String, Provider)>::with_capacity(total);
    for (source, scan) in sources.iter().zip(scans) {
        match (source, scan?) {
            (Source::Archive { path, .. }, Scanned::Archive(archive, keys, identity)) => {
                let archive_index = archive_paths.len();
                archive_paths.push(path.clone());
                archive_lens.push(archive.len());
                archive_identity.push(identity);
                archive_metadata.push(archive.metadata());
                handles.push(Some(archive));
                flat.extend(keys.into_iter().map(|(key, entry)| {
                    (
                        key,
                        Provider::Archive {
                            archive: archive_index,
                            entry,
                        },
                    )
                }));
            }
            (_, Scanned::Loose(files)) => {
                flat.extend(
                    files
                        .into_iter()
                        .map(|(key, path)| (key, Provider::Loose { path })),
                );
            }
            _ => unreachable!("scan result matches its source"),
        }
    }

    // `flat` is in priority order and the sort is stable, so equal keys keep
    // their priority order: the first provider of an asset wins.
    flat.sort_by(|a, b| a.0.cmp(&b.0));
    let mut entries = Vec::<IndexEntry>::with_capacity(flat.len());
    for (key, provider) in flat {
        match entries.last_mut() {
            Some(last) if last.key == key => last.rest.push(provider),
            _ => entries.push(IndexEntry {
                key,
                first: provider,
                rest: Vec::new(),
            }),
        }
    }
    let archive_stock = archive_paths
        .iter()
        .map(|path| is_stock_asset_archive(path))
        .collect();
    let idle_archives = archive_paths.iter().map(|_| Mutex::default()).collect();
    Ok((
        VfsIndex {
            jk2_version,
            jk2_pure: pure,
            archive_paths,
            archive_lens,
            archive_identity,
            archive_metadata,
            archive_stock,
            entries,
            search_dirs: dirs.to_vec(),
            idle_archives,
        },
        handles,
    ))
}

struct Fingerprint {
    hash: u64,
    racy: bool,
}

/// Cheap summary of everything the index is derived from: every directory's
/// modification time and listing beneath the search directories, plus the size
/// and modification time of each mounted package. Adding, removing or renaming
/// a PK3 or loose file moves it; walking it costs a few `read_dir` calls
/// instead of parsing every package.
fn fingerprint_search_dirs(dirs: &[PathBuf]) -> Fingerprint {
    let mut hasher = DefaultHasher::new();
    let mut newest = SystemTime::UNIX_EPOCH;
    // A checkbox change invalidates the shared index even when no filesystem
    // modification time changes. Existing readers keep their old Arc until refreshed.
    package_policy().read().unwrap_or_else(PoisonError::into_inner)
        .generation.hash(&mut hasher);
    for dir in dirs {
        dir.hash(&mut hasher);
        fingerprint_tree(dir, true, !is_package_only_dir(dir), &mut hasher, &mut newest);
    }
    let racy = SystemTime::now()
        .duration_since(newest)
        .map_or(true, |age| age < RACY_WINDOW);
    Fingerprint {
        hash: hasher.finish(),
        racy,
    }
}

fn fingerprint_tree(dir: &Path, top: bool, recurse: bool, hasher: &mut DefaultHasher, newest: &mut SystemTime) {
    let modified = fs::metadata(dir).and_then(|metadata| metadata.modified()).ok();
    modified.hash(hasher);
    if let Some(modified) = modified {
        *newest = (*newest).max(modified);
    }
    let Ok(read) = fs::read_dir(dir) else {
        0u8.hash(hasher);
        return;
    };
    let mut children = Vec::<(OsString, bool, Option<(u64, Option<SystemTime>)>)>::new();
    for entry in read.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() || (file_type.is_dir() && !recurse) {
            continue;
        }
        let stamp = (top && file_type.is_file() && is_archive_package(&entry.path()))
            .then(|| entry.metadata().ok())
            .flatten()
            .map(|metadata| (metadata.len(), metadata.modified().ok()));
        if let Some((_, Some(modified))) = stamp {
            *newest = (*newest).max(modified);
        }
        children.push((entry.file_name(), file_type.is_dir(), stamp));
    }
    children.sort_by(|a, b| a.0.cmp(&b.0));
    children.len().hash(hasher);
    for (name, is_dir, stamp) in &children {
        name.hash(hasher);
        is_dir.hash(hasher);
        stamp.hash(hasher);
    }
    for (name, is_dir, _) in &children {
        if *is_dir {
            fingerprint_tree(&dir.join(name), false, true, hasher, newest);
        }
    }
}

struct CachedIndex {
    fingerprint: u64,
    racy: bool,
    index: Arc<VfsIndex>,
}

type CacheSlot = Arc<Mutex<Option<CachedIndex>>>;

// The same directories can be inspected in different games/versions by menus.
// Their compatible namespaces must never reuse one another's cached index.
type IndexCacheKey = (Vec<PathBuf>, Option<u8>);

fn index_cache() -> &'static Mutex<HashMap<IndexCacheKey, CacheSlot>> {
    static CACHE: std::sync::OnceLock<Mutex<HashMap<IndexCacheKey, CacheSlot>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// `JKA_VFS_CACHE=0` rebuilds the index on every open (the pre-cache behavior),
/// as an escape hatch for file systems whose directory timestamps are unreliable.
fn index_cache_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("JKA_VFS_CACHE").map_or(true, |value| value != "0"))
}

/// The index for `dirs`, from the process-wide cache while the file system still
/// matches the fingerprint it was built under, otherwise freshly built (in
/// parallel). The archive handles are returned only when this call built the
/// index, so the first caller does not reopen them.
///
/// A concurrent open of the same directories (for example the startup prewarm
/// thread and the renderer) waits on the slot and then reuses the result rather
/// than building twice.
fn shared_index(dirs: &[PathBuf], jk2_version: Option<u8>) -> Result<(Arc<VfsIndex>, Option<ArchiveHandles>), Box<dyn Error>> {
    if !index_cache_enabled() {
        let (index, handles) = build_index(dirs, jk2_version)?;
        return Ok((Arc::new(index), Some(handles)));
    }
    let slot = {
        let mut cache = index_cache().lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(cache.entry((dirs.to_vec(), jk2_version)).or_default())
    };
    let mut cached = slot.lock().unwrap_or_else(PoisonError::into_inner);
    let fingerprint = fingerprint_search_dirs(dirs);
    if let Some(entry) = cached.as_ref() {
        if !entry.racy && entry.fingerprint == fingerprint.hash {
            return Ok((Arc::clone(&entry.index), None));
        }
    }
    let build_generation = package_policy().read().unwrap_or_else(PoisonError::into_inner).generation;
    let (mut index, mut handles) = build_index(dirs, jk2_version)?;
    let mut fingerprint = fingerprint;
    // If Apply raced the scan, retry against the new generation. Avoid walking
    // the entire filesystem a second time unless that race actually happened.
    if package_policy().read().unwrap_or_else(PoisonError::into_inner).generation != build_generation {
        fingerprint = fingerprint_search_dirs(dirs);
        (index, handles) = build_index(dirs, jk2_version)?;
    }
    let index = Arc::new(index);
    *cached = Some(CachedIndex {
        fingerprint: fingerprint.hash,
        racy: fingerprint.racy,
        index: Arc::clone(&index),
    });
    Ok((index, Some(handles)))
}

impl Drop for AssetSearchPath {
    fn drop(&mut self) {
        for (index, archive) in self.archives.drain(..).enumerate() {
            let Some(archive) = archive else {
                continue;
            };
            let mut idle = self.shared.idle_archives[index]
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if idle.len() < MAX_IDLE_ARCHIVE_HANDLES {
                idle.push(archive);
            }
        }
    }
}

/// Backwards-compatible name for callers outside this workspace. New code should
/// use `AssetSearchPath`, which now represents PK3 and loose assets together.
pub type StockPackages = AssetSearchPath;

fn is_stock_asset_archive(path: &Path) -> bool {
    let in_base = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("base"));
    in_base
        && path.file_name().is_some_and(|name| {
            matches!(
                name.to_string_lossy().to_ascii_lowercase().as_str(),
                "assets0.pk3" | "assets1.pk3" | "assets2.pk3" | "assets3.pk3" | "assets5.pk3"
            )
        })
}

fn is_archive_package(path: &Path) -> bool {
    if path
        .extension()
        .is_some_and(|ext| {
            let ext = ext.to_string_lossy();
            ext.eq_ignore_ascii_case("pk3") || ext.eq_ignore_ascii_case("pk4")
        })
    {
        return true;
    }
    // Rend2 map packs commonly keep generated reflection probes in a sibling
    // `cubemaps.zip` rather than renaming the generated archive to .pk3. Stock
    // JKA treats arbitrary .zip files as opaque files, so keep this narrowly
    // scoped instead of mounting every ZIP in GameData.
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("cubemaps.zip"))
}

fn collect_loose_files(
    root: &Path,
    directory: &Path,
    output: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase());

    for entry in entries {
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            collect_loose_files(root, &path, output)?;
            continue;
        }
        if !file_type.is_file() || is_archive_package(&path) {
            continue;
        }
        let relative = path.strip_prefix(root)?;
        let name = relative.to_string_lossy().replace('\\', "/");
        validate_asset_name(&name)?;
        output.push((normalize_asset_name(&name), path));
    }
    Ok(())
}

fn normalize_asset_name(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}

fn validate_asset_name(entry: &str) -> Result<(), Box<dyn std::error::Error>> {
    if entry.is_empty()
        || entry
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        || entry.contains(['\\', ':', '\0'])
    {
        return Err("invalid package-relative asset name".into());
    }
    Ok(())
}

pub fn read_stock(
    base: &Path,
    entry: &str,
    max_bytes: usize,
) -> Result<Asset, Box<dyn std::error::Error>> {
    validate_asset_name(entry)?;
    let mut assets = AssetSearchPath::open(base)?;
    assets
        .read(entry, max_bytes)?
        .ok_or_else(|| format!("{entry} not found under {}", base.display()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloaded_pk3_mounts_only_for_session_checksum_and_wins_same_directory() {
        let root = test_root("downloaded-session-mount");
        let base = root.join("base");
        fs::create_dir_all(&base).unwrap();
        let qpath = "maps/test.bsp";
        let ordinary = base.join("zz_local.pk3");
        let wanted = base.join("dl_requested.pk3");
        let unwanted = base.join("dl_unrelated.pk3");
        write_package(&ordinary, qpath, b"ordinary");
        write_package(&wanted, qpath, b"referenced");
        write_package(&unwanted, "maps/other.bsp", b"unrelated");
        let wanted_checksum = crate::pak_checksum::pk3_checksum(&wanted).unwrap();
        let unwanted_checksum = crate::pak_checksum::pk3_checksum(&unwanted).unwrap();
        assert_ne!(wanted_checksum, unwanted_checksum);
        set_server_referenced_paks(&[]);
        let mut assets = AssetSearchPath::open(&base).unwrap();
        assert_eq!(assets.read(qpath, 64).unwrap().unwrap().bytes, b"ordinary");
        assert!(!assets.contains_qpath("maps/other.bsp"));
        assert!(!package_enabled(&wanted));
        assert!(package_available_for_download(&wanted));

        assert!(set_server_referenced_paks(&[wanted_checksum]));
        // Existing readers retain their immutable snapshot until refreshed.
        assert_eq!(assets.read(qpath, 64).unwrap().unwrap().bytes, b"ordinary");
        assets.refresh().unwrap();
        assert_eq!(assets.read(qpath, 64).unwrap().unwrap().bytes, b"referenced");
        assert_eq!(assets.indexed_providers(qpath)[0].source, wanted);
        assert!(!assets.contains_qpath("maps/other.bsp"));
        assert!(package_enabled(&wanted));
        assert!(!package_enabled(&unwanted));
        assert!(!set_server_referenced_paks(&[wanted_checksum]));

        assert!(set_server_referenced_paks(&[unwanted_checksum]));
        assets.refresh().unwrap();
        assert_eq!(assets.read(qpath, 64).unwrap().unwrap().bytes, b"ordinary");
        assert!(assets.contains_qpath("maps/other.bsp"));
        assert!(set_server_referenced_paks(&[]));
        assets.refresh().unwrap();
        assert!(!assets.contains_qpath("maps/other.bsp"));
        drop(assets);
        for path in [&ordinary, &wanted, &unwanted] { fs::remove_file(path).unwrap(); }
        fs::remove_dir(&base).unwrap();
        fs::remove_dir(&root).unwrap();
    }

    #[test]
    fn jk2_version_rules_stay_with_each_asset_view() {
        let root = test_root("jk2-version-views");
        let base = root.join("base");
        fs::create_dir_all(&base).unwrap();
        let stock = base.join("assets1.pk3");
        let patch = base.join("assets2.pk3");
        let addon = base.join("o104_test.pk3");
        let icon = "gfx/mp/chat_icon.tga";
        let module = "vm/cgame.qvm";
        write_package(&stock, module, b"1.02");
        write_package_entries(&patch, &[(module, b"1.03"), (icon, b"icon")]);
        write_package(&addon, "textures/versioned.tga", b"1.04 artwork");
        let mut old = AssetSearchPath::open_search_dirs_for_game([&base], Some(2)).unwrap();
        let mut new = AssetSearchPath::open_search_dirs_for_game([&base], Some(4)).unwrap();
        let mut jka = AssetSearchPath::open_search_dirs_for_game([&base], None).unwrap();
        assert_eq!(old.indexed_providers(icon)[0].source, patch);
        assert_eq!(old.read(icon, 32).unwrap().unwrap().bytes, b"icon");
        assert_eq!(old.read(module, 32).unwrap().unwrap().source, stock);
        assert!(!old.contains_qpath("textures/versioned.tga"));
        assert_eq!(new.read(module, 32).unwrap().unwrap().source, patch);
        assert!(new.contains_qpath("textures/versioned.tga"));
        assert_eq!(jka.read(module, 32).unwrap().unwrap().source, patch);
        assert!(jka.contains_qpath("textures/versioned.tga"));
        assert!(!Arc::ptr_eq(&old.shared, &new.shared));
        assert!(!Arc::ptr_eq(&new.shared, &jka.shared));
        // Opening another version must not change an existing view or refresh.
        old.refresh().unwrap();
        assert_eq!(old.jk2_version(), Some(2));
        assert_eq!(old.fork().jk2_version(), Some(2));
        assert_eq!(old.read(module, 32).unwrap().unwrap().source, stock);
        drop(old); drop(new); drop(jka);
        // Cached indexes park their archive handles; release this fixture's
        // cache entries before removing the files on Windows.
        for version in [Some(2), Some(4), None] {
            index_cache().lock().unwrap().remove(&(vec![base.clone()], version));
        }
        for path in [&stock, &patch, &addon] { fs::remove_file(path).unwrap(); }
        fs::remove_dir(base).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn jk2_patch_art_remains_visible_with_version_correct_modules() {
        use crate::jk2_pure::Jk2PurePolicy;
        let root = test_root("jk2-patch-art");
        let base = root.join("base");
        fs::create_dir_all(&base).unwrap();
        let stock = base.join("assets1.pk3");
        let patch = base.join("assets2.pk3");
        let update = base.join("assets5.pk3");
        let icon = "gfx/mp/chat_icon.tga";
        let shader = "shaders/mp.shader";
        let modules = ["vm/cgame.qvm", "vm/ui.qvm", "vm/jk2mpgame.qvm"];
        write_package_entries(&stock, &[
            (modules[0], b"1.02"), (modules[1], b"1.02"), (modules[2], b"1.02"),
            ("maps/test.bsp", b"map"),
        ]);
        write_package_entries(&patch, &[
            (modules[0], b"1.03"), (modules[1], b"1.03"), (modules[2], b"1.03"),
            (icon, b"chat icon"), (shader, b"gfx/mp/chat_icon { { map gfx/mp/chat_icon } }"),
        ]);
        write_package_entries(&update, &[
            (modules[0], b"1.04"), (modules[1], b"1.04"), (modules[2], b"1.04"),
        ]);
        let checksums = [&stock, &patch, &update].map(|p| crate::pak_checksum::pk3_checksum(p).unwrap());
        for version in [2, 4] {
            let dirs = vec![base.clone()];
            let policy = Arc::new(Jk2PurePolicy::resolve(dirs.clone(), version, 1234, checksums.to_vec()).unwrap());
            let (index, handles) = build_index_with_pure(&dirs, Some(Arc::clone(&policy))).unwrap();
            let mut assets = AssetSearchPath::from_shared(Arc::new(index), Some(handles));
            let providers = assets.indexed_providers(icon);
            assert_eq!(providers.len(), 1);
            assert!(providers[0].selected);
            assert_eq!(providers[0].source, patch);
            assert_eq!(assets.read(icon, 64).unwrap().unwrap().bytes, b"chat icon");
            assert_eq!(assets.read(shader, 128).unwrap().unwrap().source, patch);
            let expected_module = if version == 2 { &stock } else { &update };
            for module in modules {
                assert_eq!(&assets.read(module, 64).unwrap().unwrap().source, expected_module);
                if version == 2 {
                    assert_eq!(assets.indexed_providers(module).len(), 1);
                }
            }
            let reply = policy.reply(&assets, "test").unwrap();
            let module_checksum = crate::pak_checksum::pk3_pure_checksum(expected_module, 1234).unwrap();
            assert!(String::from_utf8(reply.command).unwrap().starts_with(&format!("cp {module_checksum} {module_checksum} @ ")));
            assert_eq!(reply.reported_paks, if version == 2 { 2 } else { 3 }, "patch art is reported when the server lists its package");
        }
        for path in [&stock, &patch, &update] { fs::remove_file(path).unwrap(); }
        fs::remove_dir(base).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn jk2_pure_filters_every_read_route_and_keeps_policy_identity() {
        use crate::jk2_pure::{parse_checksums, Jk2PurePolicy};
        let root = test_root("jk2-pure-policy");
        let base = root.join("base"); let game = root.join("mod");
        fs::create_dir_all(&base).unwrap(); fs::create_dir_all(&game).unwrap();
        let stock = base.join("assets0.pk3"); let patch = base.join("assets5.pk3");
        let allowed = base.join("z_allowed.pk3"); let duplicate = game.join("override.pk3");
        // Unknown mod packages may supply QVMs in JK2MV; unknown base packages
        // may only supply artwork. Keep this unlisted mod below override.pk3.
        let forbidden = game.join("a_forbidden.pk3"); let companion = base.join("zzz_companion.zip");
        write_package_entries(&stock, &[("vm/cgame.qvm", b"cgame"), ("vm/ui.qvm", b"ui"), ("maps/test.bsp", b"map"), ("image.jpg", b"stock")]);
        write_package_entries(&patch, &[("vm/cgame.qvm", b"patch-cgame"), ("vm/ui.qvm", b"patch-ui")]);
        write_package(&allowed, "image.jpg", b"allowed");
        write_package(&duplicate, "image.jpg", b"allowed");
        write_package_entries(&forbidden, &[("vm/cgame.qvm", b"wrong-module"), ("image.jpg", b"wrong-image")]);
        write_package(&companion, "image.jpg", b"companion");
        fs::write(base.join("loose.jpg"), b"not allowed").unwrap();
        fs::write(base.join("local.cfg"), b"local setting").unwrap();
        let sums = [&stock, &patch, &allowed].map(|path| crate::pak_checksum::pk3_checksum(path).unwrap());
        let dirs = vec![game.clone(), base.clone()];
        let policy = Arc::new(Jk2PurePolicy::resolve(dirs.clone(), 2, 1234, sums.to_vec()).unwrap());
        // Like JKA, local packages the server did not list still mount; they are
        // just never reported (`reply` below only names listed packages).
        assert!(policy.allows_package(&patch));
        assert!(policy.allows_package(&forbidden));
        let (index, handles) = build_index_with_pure(&dirs, Some(Arc::clone(&policy))).unwrap();
        let mut assets = AssetSearchPath::from_shared(Arc::new(index), Some(handles));
        assets.set_allow_asset_overrides(false);
        assert_eq!(assets.read("image.jpg", 64).unwrap().unwrap().source, duplicate);
        assert_eq!(assets.read_stock("image.jpg", 64).unwrap().unwrap().bytes, b"allowed");
        assert!(assets.read("loose.jpg", 64).unwrap().is_some());
        assert!(assets.contains_qpath("loose.jpg"));
        assert_eq!(assets.read_from_source("image.jpg", 64, &forbidden).unwrap().unwrap().bytes, b"wrong-image");
        assert!(assets.read_from_source("image.jpg", 64, &companion).unwrap().is_none());
        assert_eq!(assets.read_prefix("local.cfg", 5).unwrap().unwrap().bytes, b"local");
        // The unlisted package shadows the module locally, but the reply below
        // still reports the listed stock package that provides it.
        assert_eq!(assets.read("vm/cgame.qvm", 64).unwrap().unwrap().source, forbidden);
        assert_eq!(assets.fork().jk2_version(), Some(2));
        let reply = policy.reply(&assets, "test").unwrap();
        assert_eq!(reply.reported_paks, 2, "duplicate package checksum is reported once");
        let stock_pure = crate::pak_checksum::pk3_pure_checksum(&stock, 1234).unwrap();
        let addon_pure = crate::pak_checksum::pk3_pure_checksum(&allowed, 1234).unwrap();
        assert_eq!(String::from_utf8(reply.command).unwrap(), format!("cp {stock_pure} {stock_pure} @ {addon_pure} {stock_pure} {}", (1234u32 ^ addon_pure as u32 ^ stock_pure as u32 ^ 2) as i32));
        let next = Arc::new(Jk2PurePolicy::resolve(dirs.clone(), 4, 5678, sums.to_vec()).unwrap());
        let (next_index, next_handles) = build_index_with_pure(&dirs, Some(Arc::clone(&next))).unwrap();
        let mut next_assets = AssetSearchPath::from_shared(Arc::new(next_index), Some(next_handles));
        assert_eq!(next_assets.read("vm/cgame.qvm", 64).unwrap().unwrap().source, forbidden);
        assert!(next.reply(&assets, "test").is_err(), "old readers cannot produce a new-policy reply");
        assert_eq!(assets.read("vm/cgame.qvm", 64).unwrap().unwrap().source, forbidden);
        let missing = Arc::new(Jk2PurePolicy::resolve(dirs.clone(), 4, 5678, vec![sums[2]]).unwrap());
        let (missing_index, missing_handles) = build_index_with_pure(&dirs, Some(Arc::clone(&missing))).unwrap();
        let missing_assets = AssetSearchPath::from_shared(Arc::new(missing_index), Some(missing_handles));
        assert!(missing.reply(&missing_assets, "test").unwrap_err().contains("vm/cgame.qvm"));
        assert!(parse_checksums(b"1 -2 nope").is_err());
        assert!(parse_checksums(b"").is_err());
        assert_eq!(parse_checksums(b"1 -2 3").unwrap(), [1, -2, 3]);
        drop(missing_assets); drop(next_assets); drop(assets);
        // Only remove exact files created by this fixture; no recursive cleanup.
        for path in [&stock, &patch, &allowed, &duplicate, &forbidden, &companion, &base.join("loose.jpg"), &base.join("local.cfg")] { fs::remove_file(path).unwrap(); }
        fs::remove_dir(game).unwrap(); fs::remove_dir(base).unwrap(); fs::remove_dir(root).unwrap();
    }
    use std::io::Write;

    #[test]
    fn cinematic_metadata_prefix_reads_preserve_vfs_precedence_without_loading_payloads() {
        let root=test_root("cinematic-prefix");let base=root.join("base");let game=root.join("game");
        fs::create_dir_all(&base).unwrap();fs::create_dir_all(&game).unwrap();
        let qpath="models/players/_humanoid_test/_humanoid_test.gla";
        write_package(&base.join("assets1.pk3"),qpath,b"stock-header-large-payload");
        write_package(&game.join("override.pk3"),qpath,b"mod-header-large-payload");
        fs::write(game.join("loose.bin"),b"loose-header-large-payload").unwrap();
        let mut assets=AssetSearchPath::open_game(&base,Some(&game)).unwrap();
        assert!(assets.read(qpath,5).is_err());
        assert_eq!(assets.read_prefix(qpath,5).unwrap().unwrap().bytes,b"mod-h");
        assets.set_allow_asset_overrides(false);
        assert_eq!(assets.read_prefix(qpath,5).unwrap().unwrap().bytes,b"stock");
        assert_eq!(assets.fork().read_prefix(qpath,5).unwrap().unwrap().bytes,b"stock");
        assert_eq!(assets.read_prefix("loose.bin",5).unwrap().unwrap().bytes,b"loose");
        assert!(assets.read_prefix("missing.gla",100).unwrap().is_none());
        drop(assets);
        // Delete only the exact fixture files; no recursive workspace cleanup.
        fs::remove_file(game.join("loose.bin")).unwrap();fs::remove_file(game.join("override.pk3")).unwrap();
        fs::remove_file(base.join("assets1.pk3")).unwrap();fs::remove_dir(game).unwrap();fs::remove_dir(base).unwrap();fs::remove_dir(root).unwrap();
    }

    fn write_package(path: &Path, name: &str, content: &[u8]) {
        write_package_entries(path, &[(name, content)]);
    }

    fn write_package_entries(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, content) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
    }

    fn test_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "jka-assets-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    /// Simulate a PK3 whose ZIP CRC metadata is wrong but whose compressed
    /// bytes are intact. Change both local and central header values so the
    /// archive itself is still structurally consistent.
    fn break_first_entry_crc(path: &Path) {
        let mut contents = fs::read(path).unwrap();
        let local = contents.windows(4).position(|s| s == b"PK\x03\x04").unwrap();
        let central = contents.windows(4).position(|s| s == b"PK\x01\x02").unwrap();
        let actual = u32::from_le_bytes(contents[central + 16..central + 20].try_into().unwrap());
        let wrong = (actual ^ 0xffff_ffff).to_le_bytes();
        contents[local + 14..local + 18].copy_from_slice(&wrong);
        contents[central + 16..central + 20].copy_from_slice(&wrong);
        fs::write(path, contents).unwrap();
    }

    #[test]
    fn bad_zip_crc_with_valid_compressed_data_is_readable() {
        let root = test_root("bad-entry-crc");
        let base = root.join("base");
        fs::create_dir_all(&base).unwrap();
        let package = base.join("bad_crc.pk3");
        let qpath = "textures/test/crc.jpg";
        let image_bytes = b"intact texture payload in a PK3 with a bad CRC";
        write_package(&package, qpath, image_bytes);
        break_first_entry_crc(&package);

        // The ZIP crate must still reject the checksum on its normal path.
        let mut plain_zip = zip::ZipArchive::new(File::open(&package).unwrap()).unwrap();
        let mut plain_file = plain_zip.by_index(0).unwrap();
        let mut plain_bytes = Vec::new();
        let err = plain_file.read_to_end(&mut plain_bytes).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(err.to_string(), "Invalid checksum");
        drop(plain_file);
        drop(plain_zip);

        // Our VFS retries CRC-only failures, keeping the actual image bytes.
        let mut assets = AssetSearchPath::open(&base).unwrap();
        let loaded = assets.read(qpath, 1024).unwrap().unwrap();
        assert_eq!(loaded.bytes, image_bytes);
        assert_eq!(loaded.source, package);
        // Even CRC-tolerant reads still enforce the expanded-size limit.
        assert!(assets.read(qpath, image_bytes.len() - 1).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn arbitrary_pk3_names_and_priority_are_indexed() {
        let root = test_root("pk3-priority");
        let base = root.join("base");
        let mod_dir = root.join("mymod");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&mod_dir).unwrap();
        write_package(&base.join("assets0.pk3"), "maps/mp/test.bsp", b"stock");
        write_package(&base.join("zz_patch.pk3"), "MAPS/MP/TEST.BSP", b"patch");
        write_package(&mod_dir.join("custom.pk3"), "maps/mp/test.bsp", b"mod");
        let mut assets = AssetSearchPath::open_game(&base, Some(&mod_dir)).unwrap();
        let asset = assets.read("maps/mp/test.bsp", 16).unwrap().unwrap();
        assert_eq!(asset.bytes, b"mod");
        assert!(asset.source.ends_with("custom.pk3"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pk4_is_the_same_zip_package_as_pk3_with_unchanged_priority() {
        let root = test_root("pk4-package-priority");
        let base = root.join("base");
        let game = root.join("japro");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&game).unwrap();
        let qpath = "models/players/example/model.glm";
        let base_pk3 = base.join("shared.pk3");
        let base_pk4 = base.join("shared.pk4");
        let mod_pk3 = game.join("addon.pk3");
        let mod_pk4 = game.join("z_enhanced.PK4");
        write_package(&base_pk3, qpath, b"base pk3");
        write_package(&base_pk4, qpath, b"base pk4");
        write_package(&mod_pk3, qpath, b"mod pk3");
        write_package_entries(&mod_pk4, &[
            (qpath, &b"mod pk4"[..]),
            ("models/players/example/enhanced.json", &b"enhanced metadata"[..]),
        ]);

        let mut assets = AssetSearchPath::open_search_dirs([&game, &base]).unwrap();
        assert_eq!(assets.read(qpath, 64).unwrap().unwrap().bytes, b"mod pk4");
        assert_eq!(assets.read("models/players/example/enhanced.json", 64).unwrap().unwrap().bytes,
            b"enhanced metadata");
        let providers = assets.indexed_providers(qpath);
        let paths = providers.iter().map(|info| info.source.as_path()).collect::<Vec<_>>();
        assert_eq!(paths, vec![mod_pk4.as_path(), mod_pk3.as_path(),
            base_pk4.as_path(), base_pk3.as_path()]);
        assert!(providers.iter().all(|info| info.archive));
        assert!(!assets.contains_qpath("shared.pk4"), "package files are mounts, not loose qpaths");
        assert!(is_archive_package(Path::new("example.PK4")));
        assert!(!is_archive_package(Path::new("example.zip")));
        drop(assets);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn disabling_package_and_refresh_reverts_to_lower_priority_provider() {
        let root = test_root("pk4-manager-remount");
        let base = root.join("base");
        fs::create_dir_all(&base).unwrap();
        let qpath = "textures/test/override.tga";
        let stock = base.join("assets0.pk3");
        let optional = base.join("zz_optional.pk4");
        write_package(&stock, qpath, b"stock");
        write_package(&optional, qpath, b"optional");
        let mut assets = AssetSearchPath::open(&base).unwrap();
        assert_eq!(assets.read(qpath, 32).unwrap().unwrap().bytes, b"optional");
        let mut disabled = HashSet::new();
        disabled.insert(optional.clone());
        apply_disabled_packages(&base, None, &disabled).unwrap();
        assert!(!package_enabled(&optional));
        assert!(package_enabled(&stock));
        assert_eq!(installed_packages(&base, None).len(), 2);
        // Existing index stays valid until its owner explicitly refreshes.
        assert_eq!(assets.read(qpath, 32).unwrap().unwrap().bytes, b"optional");
        assets.refresh().unwrap();
        assert_eq!(assets.read(qpath, 32).unwrap().unwrap().bytes, b"stock");
        assert!(apply_disabled_packages(&base, None, &HashSet::from([stock.clone()])).is_err());
        apply_disabled_packages(&base, None, &HashSet::new()).unwrap();
        assets.refresh().unwrap();
        assert_eq!(assets.read(qpath, 32).unwrap().unwrap().bytes, b"optional");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dir_lists_mounted_files_with_taystjk_depth_and_suffix_rules() {
        let root = test_root("dir-listing");
        let base = root.join("base");
        let mod_dir = root.join("dirmod");
        fs::create_dir_all(base.join("maps/mp")).unwrap();
        fs::create_dir_all(mod_dir.join("maps")).unwrap();
        write_package(&base.join("assets0.pk3"), "maps/mp/ffa3.bsp", b"base");
        write_package(&mod_dir.join("override.pk3"), "MAPS/MP/FFA3.BSP", b"mod");
        write_package(&base.join("deep.pk3"), "maps/mp/extra/deep.bsp", b"deep");
        write_package(&base.join("other.pk3"), "maps2/other.bsp", b"other");
        fs::write(mod_dir.join("maps/local.bsp"), b"loose").unwrap();
        fs::write(mod_dir.join("maps/source.map"), b"source").unwrap();
        fs::write(base.join("maps/mp/loose.bsp"), b"nested loose").unwrap();
        let assets = AssetSearchPath::open_game(&base, Some(&mod_dir)).unwrap();
        assert_eq!(assets.list_directory("MAPS", ".BSP").unwrap(), vec!["local.bsp", "mp/ffa3.bsp"]);
        assert_eq!(assets.list_directory("maps/", "bsp").unwrap(), vec!["local.bsp", "mp/extra/deep.bsp", "mp/ffa3.bsp"]);
        assert_eq!(assets.list_directory("maps/mp", "bsp").unwrap(), vec!["extra/deep.bsp", "ffa3.bsp", "loose.bsp"]);
        assert!(assets.list_directory("maps", ".cfg").unwrap().is_empty());
        assert_eq!(assets.list_directory("maps", "/").unwrap(), vec!["mp"]);
        assert_eq!(assets.list_directory("", ".pk3").unwrap(), vec!["assets0.pk3", "deep.pk3", "other.pk3", "override.pk3"]);
        assert!(assets.list_directory("../maps", "").is_err());
        assert!(assets.list_directory("C:/maps", "").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn which_index_lists_active_and_shadowed_pk3_sources() {
        let root = test_root("which-provenance");
        let base = root.join("base");
        let mod_dir = root.join("whichmod");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&mod_dir).unwrap();
        let qpath = "models/players/test/model_default.skin";
        write_package(&base.join("assets0.pk3"), qpath, b"retail skin");
        write_package(&mod_dir.join("custom.pk3"), qpath, b"custom skin");
        let mut assets = AssetSearchPath::open_game(&base, Some(&mod_dir)).unwrap();
        let found = assets.indexed_providers("MODELS/PLAYERS/TEST/MODEL_DEFAULT.SKIN");
        assert_eq!(found.len(), 2);
        assert!(found[0].source.ends_with("custom.pk3") && found[0].archive && found[0].selected);
        assert!(found[1].source.ends_with("assets0.pk3") && !found[1].selected);
        assets.set_allow_asset_overrides(false);
        let stock = assets.indexed_providers(qpath);
        assert!(!stock[0].selected && stock[1].selected);
        assert!(assets.indexed_providers("../secret").is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn trace_index_provider_respects_stock_first_and_never_reads() {
        let root = test_root("trace-provider-priority");
        let base = root.join("base");
        let mod_dir = root.join("testmod");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&mod_dir).unwrap();
        write_package(&base.join("assets0.pk3"), "textures/test/base.tga", b"stock");
        write_package(&mod_dir.join("override.pk3"), "textures/test/base.tga", b"mod");
        let mut assets = AssetSearchPath::open_game(&base, Some(&mod_dir)).unwrap();
        assert!(assets.indexed_provider_path("textures/test/base.tga", false)
            .unwrap().ends_with("override.pk3"));
        assert!(assets.indexed_provider_path("textures/test/base.tga", true)
            .unwrap().ends_with("assets0.pk3"));
        assets.set_allow_asset_overrides(false);
        assert!(assets.indexed_provider_path("textures/test/base.tga", false)
            .unwrap().ends_with("assets0.pk3"));
        assert!(assets.indexed_provider_path("textures/test/missing.tga", false).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn loose_files_participate_in_jka_search_order() {
        let root = test_root("loose-priority");
        let base = root.join("base");
        let mod_dir = root.join("mymod");
        std::fs::create_dir_all(base.join("maps")).unwrap();
        std::fs::create_dir_all(mod_dir.join("maps")).unwrap();
        std::fs::create_dir_all(mod_dir.join("shaders")).unwrap();

        write_package(&base.join("assets0.pk3"), "maps/test.bsp", b"base-pk3");
        std::fs::write(base.join("maps/test.bsp"), b"base-loose").unwrap();
        std::fs::write(mod_dir.join("maps/test.bsp"), b"mod-loose").unwrap();
        std::fs::write(mod_dir.join("maps/source.map"), b"source-map").unwrap();
        std::fs::write(mod_dir.join("shaders/dev.shader"), b"shader").unwrap();

        let mut assets = AssetSearchPath::open_game(&base, Some(&mod_dir)).unwrap();
        let bsp = assets.read("maps/test.bsp", 32).unwrap().unwrap();
        assert_eq!(bsp.bytes, b"mod-loose");
        assert!(bsp.source.ends_with("mymod/maps/test.bsp"));

        let map = assets.read("maps/source.map", 32).unwrap().unwrap();
        assert_eq!(map.bytes, b"source-map");
        assert!(assets.names().any(|name| name == "shaders/dev.shader"));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refresh_discovers_new_loose_files_and_packages() {
        let root = test_root("refresh-search-path");
        let base = root.join("base");
        std::fs::create_dir_all(base.join("maps")).unwrap();

        let mut assets = AssetSearchPath::open(&base).unwrap();
        assert!(assets.read("maps/new.map", 32).unwrap().is_none());
        assert!(assets.read("textures/new/image.tga", 32).unwrap().is_none());

        std::fs::write(base.join("maps/new.map"), b"loose-new").unwrap();
        write_package(
            &base.join("zz_new.pk3"),
            "textures/new/image.tga",
            b"packed-new",
        );

        // The old index remains stable until the explicit refresh boundary.
        assert!(assets.read("maps/new.map", 32).unwrap().is_none());
        assert!(assets.read("textures/new/image.tga", 32).unwrap().is_none());

        assets.refresh().unwrap();
        assert_eq!(
            assets.read("maps/new.map", 32).unwrap().unwrap().bytes,
            b"loose-new"
        );
        assert_eq!(
            assets
                .read("textures/new/image.tga", 32)
                .unwrap()
                .unwrap()
                .bytes,
            b"packed-new"
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pk3_beats_loose_file_within_the_same_game_directory() {
        let root = test_root("pk3-before-loose");
        let base = root.join("base");
        std::fs::create_dir_all(base.join("textures/test")).unwrap();
        write_package(
            &base.join("assets0.pk3"),
            "textures/test/wall.tga",
            b"packed",
        );
        std::fs::write(base.join("textures/test/wall.tga"), b"loose").unwrap();

        let mut assets = AssetSearchPath::open(&base).unwrap();
        let asset = assets.read("textures/test/wall.tga", 32).unwrap().unwrap();
        assert_eq!(asset.bytes, b"packed");
        assert!(asset.source.ends_with("assets0.pk3"));

        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn read_from_source_selects_material_package() {
        let root = test_root("material-source");
        let base = root.join("base");
        std::fs::create_dir_all(&base).unwrap();
        write_package(&base.join("assets0.pk3"), "textures/test/base.jpg", b"stock");
        write_package_entries(
            &base.join("zz_pbr.pk3"),
            &[
                ("textures/test/base.jpg", b"pbr" as &[u8]),
                ("shaders/test.mtr", b"material" as &[u8]),
            ],
        );

        let mut assets = AssetSearchPath::open(&base).unwrap();
        let material = assets.read("shaders/test.mtr", 32).unwrap().unwrap();
        assert!(material.source.ends_with("zz_pbr.pk3"));
        let image = assets
            .read_from_source("textures/test/base.jpg", 16, &material.source)
            .unwrap()
            .unwrap();
        assert_eq!(image.bytes, b"pbr");
        assert_eq!(image.source, material.source);

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_override_protection_prefers_stock_but_material_source_can_override() {
        let root = test_root("asset-override-policy");
        let base = root.join("base");
        std::fs::create_dir_all(&base).unwrap();
        write_package(&base.join("assets1.pk3"), "textures/test/base.jpg", b"stock");
        write_package_entries(
            &base.join("zz_pbr.pk3"),
            &[
                ("textures/test/base.jpg", b"pbr" as &[u8]),
                ("textures/test/new.jpg", b"new" as &[u8]),
                ("shaders/test.mtr", b"material" as &[u8]),
            ],
        );

        let mut assets = AssetSearchPath::open(&base).unwrap();
        assert_eq!(
            assets.read("textures/test/base.jpg", 16).unwrap().unwrap().bytes,
            b"pbr"
        );
        assets.set_allow_asset_overrides(false);
        let protected = assets.read("textures/test/base.jpg", 16).unwrap().unwrap();
        assert_eq!(protected.bytes, b"stock");
        assert!(protected.source.ends_with("assets1.pk3"));
        assert_eq!(
            assets.read("textures/test/new.jpg", 16).unwrap().unwrap().bytes,
            b"new"
        );

        let material = assets.read("shaders/test.mtr", 32).unwrap().unwrap();
        let material_owned = assets
            .read_from_source("textures/test/base.jpg", 16, &material.source)
            .unwrap()
            .unwrap();
        assert_eq!(material_owned.bytes, b"pbr");
        assert!(material_owned.source.ends_with("zz_pbr.pk3"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn writable_game_directory_follows_active_fs_game_even_before_it_exists() {
        let root = test_root("active-game-write-root");
        let base = root.join("base");
        let mod_dir = root.join("japro");
        std::fs::create_dir_all(&base).unwrap();

        assert_eq!(active_game_directory(&base, None), base.as_path());
        assert_eq!(
            active_game_directory(&base, Some(&mod_dir)),
            mod_dir.as_path()
        );

        // A remote fs_game may name a valid sibling that is not installed yet.
        // Writable output is still allowed to create that directory later.
        assert!(!mod_dir.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fs_game_resolves_only_gamedata_siblings() {
        let root = test_root("fs-game-resolve");
        let base = root.join("base");
        let mod_dir = root.join("JAPlus");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&mod_dir).unwrap();

        assert_eq!(resolve_fs_game_directory(&base, b"").unwrap(), None);
        assert_eq!(resolve_fs_game_directory(&base, b"base").unwrap(), None);
        assert_eq!(
            resolve_fs_game_directory(&base, b"japlus").unwrap(),
            Some(mod_dir.clone())
        );
        for bad in [b"../evil".as_slice(), b"foo/bar", b"foo\\bar", b"C:evil", b".."] {
            assert!(resolve_fs_game_directory(&base, bad).is_err(), "accepted {bad:?}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

}

#[cfg(test)]
mod filesystem_roots_tests {
    use super::*;

    #[test]
    fn four_layers_and_both_game_roots_are_isolated() {
        let base = Path::new("/client/base");
        let game = Path::new("/client/jk2");
        let roots = FilesystemRoots {
            cdpath: Some("/retail-jka".into()), jk2cdpath: Some("/retail-jk2".into()),
            ..Default::default()
        };
        assert_eq!(filesystem_search_dirs(base, Some(game), &roots), vec![
            PathBuf::from("/client/DinurdoJK/shared"),
            PathBuf::from("/client/jk2"),
            PathBuf::from("/client/base"),
            PathBuf::from("/retail-jka/base"),
        ]);
        let jk2 = FilesystemRoots {
            active_jk2: Some(4), jk2basepath: Some("/client/jk2root".into()), ..roots
        };
        let same_mod = Path::new("/client/jk2root/jk2");
        assert_eq!(filesystem_search_dirs(base, Some(same_mod), &jk2), vec![
            PathBuf::from("/client/DinurdoJK/shared"),
            PathBuf::from("/client/jk2root/jk2"),
            PathBuf::from("/client/jk2root/base"),
            PathBuf::from("/retail-jk2/base"),
        ]);
        assert_eq!(jk2_base_directory(base, &jk2), Some(PathBuf::from("/client/jk2root/base")));
        assert_eq!(filesystem_write_directory(base, Some(same_mod), &jk2), same_mod);
    }

    #[test]
    fn custom_jk2_root_is_a_root_not_a_base_folder() {
        let base = Path::new("/client/base");
        let roots = FilesystemRoots {
            jk2basepath: Some("/external/outcast".into()), active_jk2: Some(2),
            homepath: Some("/jka-home".into()), jk2homepath: Some("/jk2-home".into()),
            jk2cdpath: Some("/cd".into()), forcegame: Some("jka-mod".into()),
            jk2forcegame: Some("my-mod".into()), ..Default::default()
        };
        assert_eq!(jk2_base_directory(base, &roots), Some(PathBuf::from("/external/outcast/base")));
        // Each game has its own home root; JK2 never sees fs_homepath.
        assert_eq!(filesystem_search_dirs(base, Some(Path::new("/external/outcast/jk2")), &roots), vec![
            PathBuf::from("/external/outcast/my-mod"),
            PathBuf::from("/client/DinurdoJK/shared"),
            PathBuf::from("/jk2-home/jk2"), PathBuf::from("/external/outcast/jk2"),
            PathBuf::from("/jk2-home/base"), PathBuf::from("/external/outcast/base"),
            PathBuf::from("/cd/base"),
        ]);
        assert_eq!(filesystem_write_directory(base, None, &roots), PathBuf::from("/external/outcast/my-mod"));
        assert_eq!(filesystem_unforced_write_directory(base, None, &roots), PathBuf::from("/jk2-home/base"));
        assert_eq!(filesystem_game_layer_dirs(base, None, &roots), vec![
            PathBuf::from("/jk2-home/base"), PathBuf::from("/external/outcast/base"),
        ]);
        let jka = FilesystemRoots { active_jk2: None, ..roots };
        assert_eq!(filesystem_write_directory(base, None, &jka), PathBuf::from("/client/jka-mod"));
        assert_eq!(filesystem_unforced_write_directory(base, None, &jka), PathBuf::from("/jka-home/base"));
    }

    #[test]
    fn unset_jk2_basepath_means_no_jk2_mode() {
        let base = Path::new("/client/base");
        // Even a complete retail CD root cannot stand in for the missing root.
        let roots = FilesystemRoots { jk2cdpath: Some("/retail".into()), ..Default::default() };
        assert_eq!(jk2_root_directory(base, &roots), None);
        assert_eq!(jk2_base_directory(base, &roots), None);
        assert_eq!(missing_jk2_stock_archive(base, &roots, 2), Some("assets0.pk3"));
        let jk2 = FilesystemRoots { active_jk2: Some(2), ..roots };
        assert!(resolve_fs_game_directory_for_roots(base, b"jk2", &jk2).is_err());
    }

    #[test]
    fn forcegame_isolated_by_game_and_redirects_writes_to_highest_priority_layer() {
        let base = Path::new("/client/base");
        let roots = FilesystemRoots {
            forcegame: Some("Eternal".into()), jk2forcegame: Some("jk2-custom".into()),
            cdpath: Some("/jka-cd".into()), jk2cdpath: Some("/jk2-cd".into()),
            ..Default::default()
        };
        let jka_mod = Path::new("/client/japro");
        assert_eq!(filesystem_search_dirs(base, Some(jka_mod), &roots), vec![
            PathBuf::from("/client/Eternal"),
            PathBuf::from("/client/DinurdoJK/shared"),
            PathBuf::from("/client/japro"),
            PathBuf::from("/client/base"),
            PathBuf::from("/jka-cd/base"),
        ]);
        assert_eq!(filesystem_write_directory(base, Some(jka_mod), &roots), PathBuf::from("/client/Eternal"));
        assert_eq!(filesystem_write_directory(base, None, &roots), PathBuf::from("/client/Eternal"));
        assert_eq!(filesystem_unforced_write_directory(base, Some(jka_mod), &roots), jka_mod);
        let jk2 = FilesystemRoots {
            active_jk2: Some(4), jk2basepath: Some("/client/jk2root".into()), ..roots
        };
        let jk2_mod = Path::new("/client/jk2root/jk2");
        assert_eq!(filesystem_search_dirs(base, Some(jk2_mod), &jk2), vec![
            PathBuf::from("/client/jk2root/jk2-custom"),
            PathBuf::from("/client/DinurdoJK/shared"),
            PathBuf::from("/client/jk2root/jk2"),
            PathBuf::from("/client/jk2root/base"),
            PathBuf::from("/jk2-cd/base"),
        ]);
        assert_eq!(filesystem_write_directory(base, Some(jk2_mod), &jk2), PathBuf::from("/client/jk2root/jk2-custom"));
        assert_eq!(filesystem_write_directory(base, None, &jk2), PathBuf::from("/client/jk2root/jk2-custom"));
        assert_eq!(filesystem_unforced_write_directory(base, Some(jk2_mod), &jk2), jk2_mod);
        // Having JKA's forcegame configured must not mount it for JK2.
        let jk2_unset = FilesystemRoots { jk2forcegame: None, ..jk2.clone() };
        assert_eq!(filesystem_search_dirs(base, None, &jk2_unset).first(),
            Some(&PathBuf::from("/client/DinurdoJK/shared")));
        assert_eq!(filesystem_write_directory(base, Some(jk2_mod), &jk2_unset), jk2_mod);
        // Likewise, JK2's forced override does not leak into JKA.
        let jka_unset = FilesystemRoots { forcegame: None, active_jk2: None, ..jk2.clone() };
        assert_eq!(filesystem_search_dirs(base, None, &jka_unset).first(),
            Some(&PathBuf::from("/client/DinurdoJK/shared")));
        assert_eq!(filesystem_write_directory(base, Some(jka_mod), &jka_unset), jka_mod);
        // A JK2 override is not mapped into JKA when JK2's root is absent.
        let without_jk2_root = FilesystemRoots { jk2basepath: None, ..jk2 };
        assert_eq!(filesystem_forcegame_directory(base, &without_jk2_root, true), None);
        assert_eq!(filesystem_write_directory(base, None, &without_jk2_root),
            PathBuf::from("/client/DinurdoJK/cache/jk2-unconfigured/base"));
    }

    #[test]
    fn forcegame_write_path_is_first_read_layer_even_when_override_does_not_exist() {
        let base = Path::new("/jka/base");
        let roots = FilesystemRoots {
            forcegame: Some("test".into()),
            homepath: Some("/user/jka".into()),
            ..Default::default()
        };
        let mod_dir = Path::new("/jka/japlus");
        let forced = PathBuf::from("/jka/test");
        assert_eq!(filesystem_write_directory(base, Some(mod_dir), &roots), forced);
        assert_eq!(filesystem_search_dirs(base, Some(mod_dir), &roots).first(), Some(&forced));
        assert_eq!(filesystem_unforced_write_directory(base, Some(mod_dir), &roots),
            PathBuf::from("/user/jka/japlus"));
        assert_eq!(filesystem_write_directory(base, None, &roots), forced);
    }

    #[test]
    fn literal_mod_names_resolve_but_client_folders_are_reserved() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let install = std::env::temp_dir().join(format!("dinurdo-game-roots-{}-{unique}", std::process::id()));
        let base = install.join("base");
        std::fs::create_dir_all(&base).unwrap();
        let jk2_root = install.join("outcast");
        let jka = FilesystemRoots { jk2basepath: Some(jk2_root.clone()), ..Default::default() };
        let jk2 = FilesystemRoots { active_jk2: Some(2), ..jka.clone() };
        for name in ["jk2", "jk2_base", "jka_foo"] {
            std::fs::create_dir_all(install.join(name)).unwrap();
            std::fs::create_dir_all(jk2_root.join(name)).unwrap();
            assert_eq!(resolve_fs_game_directory_for_roots(&base, name.as_bytes(), &jka).unwrap(),
                Some(install.join(name)));
            assert_eq!(resolve_fs_game_directory_for_roots(&base, name.as_bytes(), &jk2).unwrap(),
                Some(jk2_root.join(name)));
        }
        // The exe directory is the JKA root, so a server must not reach the
        // client folder, or JK2's configured root sitting beside the mods.
        for name in ["DinurdoJK", "dinurdojk", "outcast", "OutCast"] {
            assert!(resolve_fs_game_directory_for_roots(&base, name.as_bytes(), &jka).is_err(), "{name}");
        }
        assert!(resolve_fs_game_directory_for_roots(&base, b"DinurdoJK", &jk2).is_err());
        assert!(resolve_fs_game_directory_for_roots(&base, b"../escape", &FilesystemRoots::default()).is_err());
        std::fs::remove_dir_all(install).unwrap();
    }

    #[test]
    fn stock_check_combines_only_jk2_local_and_cd_base() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let install = std::env::temp_dir().join(format!("dinurdo-stock-roots-{}-{unique}", std::process::id()));
        let base = install.join("base");
        let local = install.join("outcast/base");
        let retail = install.join("retail/base");
        for dir in [&base, &local, &retail] { std::fs::create_dir_all(dir).unwrap(); }
        std::fs::write(base.join("assets0.pk3"), b"jka").unwrap();
        let roots = FilesystemRoots {
            jk2basepath: Some(install.join("outcast")), jk2cdpath: Some(install.join("retail")),
            ..Default::default()
        };
        assert_eq!(missing_jk2_stock_archive(&base, &roots, 2), Some("assets0.pk3"));
        std::fs::write(local.join("assets0.pk3"), b"jk2").unwrap();
        std::fs::write(retail.join("assets1.pk3"), b"jk2").unwrap();
        assert_eq!(missing_jk2_stock_archive(&base, &roots, 2), None);
        assert_eq!(missing_jk2_stock_archive(&base, &roots, 4), Some("assets2.pk3"));
        std::fs::write(local.join("assets2.pk3"), b"jk2").unwrap();
        std::fs::write(retail.join("assets5.pk3"), b"jk2").unwrap();
        assert_eq!(missing_jk2_stock_archive(&base, &roots, 4), None);
        std::fs::remove_dir_all(install).unwrap();
    }

    #[test]
    fn shared_accepts_loose_files_without_scanning_client_cache() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let install = std::env::temp_dir().join(format!("dinurdo-shared-root-{}-{unique}", std::process::id()));
        let shared = install.join("DinurdoJK/shared");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("loose.txt"), b"content").unwrap();
        let mut assets = AssetSearchPath::open_search_dirs([shared]).unwrap();
        assert_eq!(assets.read("loose.txt", 1024).unwrap().unwrap().bytes, b"content");
        std::fs::remove_dir_all(install).unwrap();
    }
}
