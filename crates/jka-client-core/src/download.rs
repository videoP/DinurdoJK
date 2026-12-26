//! Shared JKA/JK2 package autodownload support.
//!
//! The server advertises referenced PK3 checksums/names in systeminfo.  We
//! download missing packages rather than a bare BSP so the map arrives with its
//! shaders, textures and other referenced assets, matching OpenJK/JK2MV's
//! CL_InitDownloads / FS_ComparePaks model.

use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    path::{Component, Path, PathBuf},
    collections::HashSet,
    sync::mpsc::Sender,
    time::Duration,
};

use jka_protocol::commands::info_value;
use rayon::prelude::*;

const MAX_HTTP_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);
/// Per address. Without it an unreachable host holds the join for the OS default.
const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_HTTP_HEADER_BYTES: u64 = 64 * 1024;
/// Reconnects after a transfer has started. A host that never delivers any data
/// is not retried, so the UDP fallback starts as soon as it did before.
const MAX_HTTP_RESUMES: u32 = 4;
const HTTP_RESUME_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
pub struct DownloadSpec {
    /// Server qpath without the implicit .pk3 suffix, e.g. `japro/maps1`.
    pub referenced_name: String,
    /// Requested qpath, e.g. `japro/maps1.pk3`.
    pub remote_name: String,
    /// Destination under GameData. Downloaded files deliberately use dl_ names,
    /// like OpenJK, so an existing user-installed PK3 is never overwritten.
    pub local_path: PathBuf,
    pub checksum: i32,
}

#[derive(Debug)]
pub enum HttpEvent {
    Started { total: Option<u64> },
    Progress { received: u64, total: Option<u64> },
    Finished(Result<(), String>),
}

/// Match OpenJK FS_PureServerSetReferencedPaks: pairs of checksum and name
/// delimit the authoritative list. Ignore excess checksums without a name;
/// use signed 32-bit values because the wire protocol prints them as integers.
/// This same list drives JKA/JK2 mount gating (also when sv_pure is off).
fn server_referenced_packages(systeminfo: &[u8]) -> Vec<(i32, String)> {
    let checksums = info_value(systeminfo, b"sv_referencedPaks").unwrap_or_default();
    let names = info_value(systeminfo, b"sv_referencedPakNames").unwrap_or_default();
    std::str::from_utf8(checksums).unwrap_or_default().split_whitespace()
        .zip(std::str::from_utf8(names).unwrap_or_default().split_whitespace())
        .filter_map(|(checksum, name)| checksum.parse::<i32>().ok()
            .map(|checksum| (checksum, name.to_owned())))
        .collect()
}

pub fn server_referenced_checksums(systeminfo: &[u8]) -> Vec<i32> {
    server_referenced_packages(systeminfo).into_iter().map(|(checksum, _)| checksum).collect()
}

pub fn referenced_downloads(
    base_dir: &Path,
    active_game_dir: Option<&Path>,
    systeminfo: &[u8],
) -> Result<Vec<DownloadSpec>, String> {
    let referenced_packages = server_referenced_packages(systeminfo);
    if referenced_packages.is_empty() {
        return Ok(Vec::new());
    }

    // Server PK3s retain the server's base/fs_game placement even when a
    // writable forcegame override is active. Downloads respect per-game
    // homepath, but never land in forcegame, CD or the other game's root.
    let roots = jka_assets::pk3::configured_filesystem_roots(base_dir);
    let download_root = download_root_for(base_dir, &roots);
    // The server's mod name is its literal directory name (no prefixes).
    let active_name = jka_assets::pk3::fs_game_name(active_game_dir);
    let active_name = active_name.as_str();

    let local_checksums = local_pk3_checksums(base_dir, active_game_dir)?;

    let mut result = Vec::new();
    for (checksum, referenced) in referenced_packages {
        let Some((game, pak)) = validate_referenced_name(&referenced) else {
            continue;
        };
        // Never fetch stock engine assets. JKA and JK2 have different
        // asset packs; JK2MV additionally protects assets5 and assetsmv.
        if game.eq_ignore_ascii_case("base") && is_stock_assets(pak, roots.active_jk2.is_some()) {
            continue;
        }
        // A remote server may only write into base or its active fs_game. This
        // prevents a malicious referencedPakNames value from creating arbitrary
        // GameData subdirectories.
        if !game.eq_ignore_ascii_case("base") && !game.eq_ignore_ascii_case(active_name) {
            continue;
        }

        // OpenJK matches server referenced packages by checksum rather than
        // filename.  The right PK3 may already be installed under another
        // name, while a same-named local PK3 may be the wrong version.
        if local_checksums.contains(&checksum) {
            continue;
        }

        let game_dir = download_root.join(game);
        let downloaded = game_dir.join(format!("dl_{pak}.pk3"));
        let local_path = if downloaded.exists() {
            game_dir.join(format!("dl_{pak}.{:08x}.pk3", checksum as u32))
        } else {
            downloaded
        };
        result.push(DownloadSpec {
            referenced_name: format!("{game}/{pak}"),
            remote_name: format!("{game}/{pak}.pk3"),
            local_path,
            checksum,
        });
    }
    Ok(result)
}


fn local_pk3_checksums(base_dir: &Path, active_game_dir: Option<&Path>) -> Result<HashSet<i32>, String> {
    // All installed, eligible PK3s count as locally available, including
    // unmounted `dl_` archives. Avoid re-downloading from fs_cdpath/other roots.
    let roots = jka_assets::pk3::configured_filesystem_roots(base_dir);
    let dirs = jka_assets::pk3::filesystem_search_dirs(base_dir, active_game_dir, &roots);

    let mut paths = Vec::new();
    for dir in dirs {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("scan {} for PK3s: {error}", dir.display())),
        };
        paths.extend(entries.flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pk3"))));
    }
    // The main thread waits for this on every gamestate; the files are independent.
    Ok(paths.par_iter().filter_map(|path| {
        if !jka_assets::pk3::package_available_for_download(path) { return None; }
        match jka_assets::pak_checksum::pk3_checksum(path) {
            Ok(checksum) => Some(checksum),
            Err(error) => {
                crate::logging::write_line_with_path(
                    crate::logging::Level::Error,
                    format_args!("[DOWNLOAD] ignoring unreadable PK3 {}: {error}", path.display()),
                    path.clone(),
                );
                None
            }
        }
    }).collect())
}

pub fn verify_pk3_checksum(path: &Path, expected: i32) -> Result<(), String> {
    let actual = jka_assets::pak_checksum::pk3_checksum(path)
        .map_err(|error| format!("could not validate downloaded PK3 {}: {error}", path.display()))?;
    if actual != expected {
        return Err(format!(
            "downloaded PK3 checksum mismatch for {} (server {:08x}, local {:08x})",
            path.display(), expected as u32, actual as u32
        ));
    }
    Ok(())
}

fn validate_referenced_name(name: &str) -> Option<(&str, &str)> {
    if name.is_empty() || name.contains('\\') || name.contains(':') || name.contains('@') {
        return None;
    }
    let path = Path::new(name);
    if path.components().any(|part| !matches!(part, Component::Normal(_))) {
        return None;
    }
    let mut parts = name.split('/');
    let game = parts.next()?;
    let pak = parts.next()?;
    if parts.next().is_some() || game.is_empty() || pak.is_empty() || pak.ends_with(".pk3") {
        return None;
    }
    Some((game, pak))
}

fn is_stock_assets(name: &str, jk2: bool) -> bool {
    let name = name.to_ascii_lowercase();
    if jk2 {
        // JK2MV FS_idPakPath: never fetch stock JK2 assets or assetsmv.
        matches!(name.as_str(), "assets0" | "assets1" | "assets2" | "assets5" | "assetsmv")
    } else {
        matches!(name.as_str(), "assets0" | "assets1" | "assets2" | "assets3")
    }
}

fn download_root_for(base_dir: &Path, roots: &jka_assets::pk3::FilesystemRoots) -> PathBuf {
    // Bypass forcegame: a referenced `japlus/foo` or `base/foo` PK3 must
    // be downloaded into that server-selected directory, not the override.
    // Preserve the JKA/JK2 homepath split even with forcegame enabled.
    let base_write = jka_assets::pk3::filesystem_unforced_write_directory(base_dir, None, roots);
    base_write.parent().unwrap_or(base_write.as_path()).to_path_buf()
}

/// JK2MV reads sv_allowDownload from CS_SERVERINFO and requires a nonzero
/// value. OpenJK/JKA's historical fallback is preserved for servers which
/// omit the key. HTTP is advertised separately by getinfo's mvhttp keys.
pub fn server_allows_udp(serverinfo: &[u8], jk2: bool) -> bool {
    match info_value(serverinfo, b"sv_allowDownload") {
        Some(value) => jka_protocol::commands::atoi(value) != 0,
        None => !jk2,
    }
}

/// TaystJK CL_InitDownloads: a server which explicitly sets
/// sv_allowDownload=0 and does not enable sv_httpDownloads must not trigger
/// a referenced-PK3 download prompt. Absent keys do *not* mean a refusal.
/// This is intentionally separate from whether an actual transport is usable.
pub fn server_disallows_downloads(serverinfo: &[u8]) -> bool {
    info_value(serverinfo, b"sv_allowDownload")
        .is_some_and(|value| !value.is_empty() && jka_protocol::commands::atoi(value) == 0)
        && info_value(serverinfo, b"sv_httpDownloads")
            .is_none_or(|value| jka_protocol::commands::atoi(value) == 0)
}

/// The transports DinurdoJK can actually use after applying TaystJK's
/// server-side download gate, the client's preferences, and HTTP discovery.
/// An advertised sv_httpDownloads=1 is not an endpoint by itself.
pub fn available_download_transports(
    serverinfo: &[u8],
    jk2: bool,
    http_endpoint_advertised: bool,
    client_http: bool,
    client_legacy: bool,
) -> (bool, bool) {
    // TaystJK/JK2MV CL_InitDownloads: cl_allowDownload 0 disables every
    // download (HTTP included); missing referenced PK3s only print a warning.
    if !client_legacy || server_disallows_downloads(serverinfo) {
        return (false, false);
    }
    let server_http = jk2 || info_value(serverinfo, b"sv_httpDownloads")
        .is_none_or(|value| jka_protocol::commands::atoi(value) != 0);
    (
        client_http && http_endpoint_advertised && server_http,
        client_legacy && server_allows_udp(serverinfo, jk2),
    )
}

/// TaystJK advertises its usable HTTP endpoint in the connectionless
/// `infoResponse`: `mvhttp` is the actual bound TCP port on the game-server
/// host, while `mvhttpurl` is an external absolute `http://` root.  The server
/// cvar `sv_httpServerPort` is configuration input and is not itself advertised.
pub fn advertised_http_base(
    info: &jka_protocol::ServerInfo,
    server: SocketAddr,
) -> Option<String> {
    if let Some(port) = info
        .get(b"mvhttp")
        .and_then(|value| String::from_utf8_lossy(value).trim().parse::<u16>().ok())
        .filter(|port| *port != 0)
    {
        let host = match server.ip() {
            std::net::IpAddr::V4(ip) => ip.to_string(),
            std::net::IpAddr::V6(ip) => format!("[{ip}]"),
        };
        return Some(format!("http://{host}:{port}"));
    }

    if let Some(endpoint) = info.get(b"mvhttpurl") {
        let endpoint = String::from_utf8_lossy(endpoint);
        let endpoint = endpoint.trim().trim_end_matches('/');
        if endpoint
            .get(..7)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
        {
            return Some(format!("http://{}", &endpoint[7..]));
        }
    }

    // Compatibility with experimental/third-party servers that expose their
    // configuration value directly. Current TaystJK does not use this key in
    // infoResponse, so it must never be required for HTTP autodownload.
    let endpoint = String::from_utf8_lossy(info.get(b"sv_httpServerPort")?)
        .trim()
        .trim_end_matches('/')
        .to_owned();
    if endpoint
        .get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
    {
        return Some(format!("http://{}", &endpoint[7..]));
    }

    let port = endpoint.parse::<u16>().ok().filter(|port| *port != 0)?;
    let host = match server.ip() {
        std::net::IpAddr::V4(ip) => ip.to_string(),
        std::net::IpAddr::V6(ip) => format!("[{ip}]"),
    };
    Some(format!("http://{host}:{port}"))
}

pub fn spawn_http_download(base_url: String, spec: DownloadSpec, tx: Sender<HttpEvent>) {
    let _ = std::thread::Builder::new()
        .name("map-http-download".into())
        .spawn(move || {
            let result = http_download(&base_url, &spec, &tx);
            let _ = tx.send(HttpEvent::Finished(result));
        });
}

/// Whether another connection could still finish the file.
#[derive(Debug)]
enum TransferError {
    Interrupted(String),
    Fatal(String),
}

fn http_download(base_url: &str, spec: &DownloadSpec, tx: &Sender<HttpEvent>) -> Result<(), String> {
    let target = format!("{}/{}", base_url.trim_end_matches('/'), encode_qpath(&spec.remote_name));
    if let Some(parent) = spec.local_path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let temp_path = temp_path_for(&spec.local_path);
    let result = http_fetch_file(&target, &temp_path, tx)
        .and_then(|()| verify_pk3_checksum(&temp_path, spec.checksum));
    if let Err(error) = result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    fs::rename(&temp_path, &spec.local_path)
        .map_err(|error| format!("install {}: {error}", spec.local_path.display()))
}

/// Download `target` to `temp_path`, continuing where it stopped when the
/// connection drops. The caller checks the finished file against the server's
/// package checksum, which also catches a file that changed between requests.
fn http_fetch_file(target: &str, temp_path: &Path, tx: &Sender<HttpEvent>) -> Result<(), String> {
    let (host, port, path) = parse_http_url(target)?;
    let mut file = File::create(temp_path).map_err(|error| format!("create {}: {error}", temp_path.display()))?;
    let mut received = 0u64;
    let mut total = None;
    let mut resumes = 0;
    loop {
        match http_transfer(&host, port, &path, &mut file, &mut received, &mut total, tx) {
            Ok(()) => break,
            Err(TransferError::Fatal(error)) => return Err(error),
            Err(TransferError::Interrupted(error)) => {
                // A closed channel means nobody is waiting for the file any more.
                if received == 0 || resumes == MAX_HTTP_RESUMES
                    || tx.send(HttpEvent::Progress { received, total }).is_err()
                {
                    return Err(error);
                }
                resumes += 1;
                std::thread::sleep(HTTP_RESUME_DELAY * resumes);
            }
        }
    }
    file.flush().map_err(|error| format!("flush {}: {error}", temp_path.display()))
}

fn http_connect(host: &str, port: u16) -> Result<TcpStream, String> {
    let addresses = (host, port).to_socket_addrs()
        .map_err(|error| format!("HTTP lookup of {host} failed: {error}"))?;
    let mut last_error = "no address found".to_owned();
    for address in addresses {
        match TcpStream::connect_timeout(&address, HTTP_CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = error.to_string(),
        }
    }
    Err(format!("HTTP connect to {host}:{port} failed: {last_error}"))
}

/// First byte and full size from `Content-Range: bytes 100-199/200`.
fn parse_content_range(value: &str) -> Option<(u64, Option<u64>)> {
    let (unit, range) = value.trim().split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") { return None; }
    let (span, size) = range.trim().split_once('/')?;
    let (first, _) = span.split_once('-')?;
    Some((first.trim().parse().ok()?, size.trim().parse().ok()))
}

/// One request. `received` is how much of `file` is known good; on a dropped
/// connection it says where the next request continues.
fn http_transfer(
    host: &str,
    port: u16,
    path: &str,
    file: &mut File,
    received: &mut u64,
    total: &mut Option<u64>,
    tx: &Sender<HttpEvent>,
) -> Result<(), TransferError> {
    use TransferError::{Fatal, Interrupted};
    let mut stream = http_connect(host, port).map_err(Interrupted)?;
    stream.set_read_timeout(Some(HTTP_TIMEOUT)).map_err(|error| Fatal(error.to_string()))?;
    stream.set_write_timeout(Some(HTTP_TIMEOUT)).map_err(|error| Fatal(error.to_string()))?;
    let header_host = if host.contains(':') { format!("[{host}]") } else { host.to_owned() };
    let host_header = if port == 80 { header_host } else { format!("{header_host}:{port}") };
    let range = if *received > 0 { format!("Range: bytes={received}-\r\n") } else { String::new() };
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: DinurdoJK/0.1\r\nAccept: application/octet-stream\r\n{range}Connection: close\r\n\r\n"
    )
    .and_then(|()| stream.flush())
    .map_err(|error| Interrupted(format!("HTTP request failed: {error}")))?;

    let mut reader = BufReader::new(stream);
    let mut content_length = None;
    let mut content_range = None;
    let mut chunked = false;
    let status_code = {
        let mut head = (&mut reader).take(MAX_HTTP_HEADER_BYTES);
        let mut status = String::new();
        head.read_line(&mut status).map_err(|error| Interrupted(format!("HTTP status failed: {error}")))?;
        if status.is_empty() { return Err(Interrupted("HTTP server closed the connection".into())); }
        let status_code = status.split_whitespace().nth(1).and_then(|code| code.parse::<u16>().ok());
        if !matches!(status_code, Some(200 | 206)) {
            return Err(Fatal(format!("HTTP server returned {} for {path}", status.trim())));
        }
        loop {
            let mut line = String::new();
            head.read_line(&mut line).map_err(|error| Interrupted(format!("HTTP headers failed: {error}")))?;
            if line == "\r\n" || line == "\n" { break; }
            if line.is_empty() {
                return Err(if head.limit() == 0 { Fatal("HTTP headers are too long".into()) }
                    else { Interrupted("HTTP server closed the connection".into()) });
            }
            if let Some((name, value)) = line.split_once(':') {
                let value = value.trim();
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.parse::<u64>().ok();
                } else if name.eq_ignore_ascii_case("content-range") {
                    content_range = parse_content_range(value);
                } else if name.eq_ignore_ascii_case("transfer-encoding")
                    && value.to_ascii_lowercase().contains("chunked")
                {
                    chunked = true;
                }
            }
        }
        status_code
    };

    if status_code == Some(206) {
        match content_range {
            Some((first, size)) if first == *received && *received > 0 => {
                *total = size.or(*total).or(content_length.map(|len| first.saturating_add(len)));
            }
            _ => return Err(Fatal("HTTP server resumed at the wrong position".into())),
        }
    } else {
        // The whole file, also from a server that does not support resuming.
        *received = 0;
        *total = content_length;
    }
    if total.is_some_and(|len| len > MAX_HTTP_DOWNLOAD_BYTES) {
        return Err(Fatal("HTTP package exceeds the 2 GiB download safety limit".into()));
    }
    // Drop anything written past the known-good part (an unfinished chunk).
    file.set_len(*received).and_then(|()| file.seek(SeekFrom::Start(*received)))
        .map_err(|error| Fatal(format!("write download: {error}")))?;
    let _ = tx.send(HttpEvent::Started { total: *total });

    if chunked {
        copy_chunked(&mut reader, file, received, *total, tx)?;
    } else {
        let limit = content_length.unwrap_or(u64::MAX);
        copy_body(&mut reader.take(limit), file, received, *total, tx)?;
    }
    if let Some(expected) = *total {
        if *received != expected {
            return Err(Interrupted(format!("HTTP package was truncated ({received}/{expected} bytes)")));
        }
    }
    Ok(())
}

fn copy_body<R: Read>(
    reader: &mut R,
    file: &mut File,
    received: &mut u64,
    total: Option<u64>,
    tx: &Sender<HttpEvent>,
) -> Result<(), TransferError> {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)
            .map_err(|error| TransferError::Interrupted(format!("HTTP body failed: {error}")))?;
        if count == 0 { return Ok(()); }
        if *received + count as u64 > MAX_HTTP_DOWNLOAD_BYTES {
            return Err(TransferError::Fatal("HTTP package exceeds the 2 GiB download safety limit".into()));
        }
        file.write_all(&buffer[..count])
            .map_err(|error| TransferError::Fatal(format!("write download: {error}")))?;
        *received += count as u64;
        let _ = tx.send(HttpEvent::Progress { received: *received, total });
    }
}

fn copy_chunked<R: BufRead>(
    reader: &mut R,
    file: &mut File,
    received: &mut u64,
    total: Option<u64>,
    tx: &Sender<HttpEvent>,
) -> Result<(), TransferError> {
    use TransferError::{Fatal, Interrupted};
    loop {
        let mut line = String::new();
        reader.by_ref().take(1024).read_line(&mut line)
            .map_err(|error| Interrupted(format!("HTTP chunk header failed: {error}")))?;
        if line.is_empty() { return Err(Interrupted("HTTP package was truncated between chunks".into())); }
        let size = line.trim().split(';').next().and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .ok_or_else(|| Fatal("HTTP server sent an invalid chunk length".into()))?;
        if size == 0 { return Ok(()); }
        let end = received.checked_add(size).filter(|end| *end <= MAX_HTTP_DOWNLOAD_BYTES)
            .ok_or_else(|| Fatal("HTTP package exceeds the 2 GiB download safety limit".into()))?;
        copy_body(&mut reader.by_ref().take(size), file, received, total, tx)?;
        if *received != end { return Err(Interrupted("HTTP package was truncated in a chunk".into())); }
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf).map_err(|error| Interrupted(format!("HTTP chunk trailer failed: {error}")))?;
        if crlf != *b"\r\n" { return Err(Fatal("HTTP server sent an invalid chunk trailer".into())); }
    }
}

fn parse_http_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .get(..7)
        .filter(|scheme| scheme.eq_ignore_ascii_case("http://"))
        .map(|_| &url[7..])
        .ok_or_else(|| "only http:// autodownload URLs are supported".to_owned())?;
    let (authority, path) = rest.split_once('/').map_or((rest, "/".to_owned()), |(a, p)| (a, format!("/{p}")));
    if authority.is_empty() { return Err("HTTP autodownload URL has no host".into()); }

    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let close = bracketed.find(']').ok_or_else(|| "HTTP autodownload URL has an invalid IPv6 host".to_owned())?;
        let host = &bracketed[..close];
        let suffix = &bracketed[close + 1..];
        let port = if suffix.is_empty() {
            80
        } else {
            suffix
                .strip_prefix(':')
                .ok_or_else(|| "HTTP autodownload URL has an invalid IPv6 authority".to_owned())?
                .parse::<u16>()
                .map_err(|_| "HTTP autodownload URL has an invalid port".to_owned())?
        };
        (host.to_owned(), port)
    } else if authority.matches(':').count() == 1 {
        let (host, port) = authority.rsplit_once(':').expect("one colon");
        let port = port.parse::<u16>().map_err(|_| "HTTP autodownload URL has an invalid port".to_owned())?;
        (host.to_owned(), port)
    } else if authority.contains(':') {
        return Err("IPv6 HTTP autodownload hosts must use [address] syntax".into());
    } else {
        (authority.to_owned(), 80)
    };
    if host.is_empty() { return Err("HTTP autodownload URL has no host".into()); }
    Ok((host, port, path))
}

fn encode_qpath(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'_' | b'-' | b'.' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn temp_path_for(final_path: &Path) -> PathBuf {
    let mut name = final_path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("download.pk3"))
        .to_os_string();
    name.push(".tmp");
    final_path.with_file_name(name)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn referenced_packages_match_checksum_to_name_and_clamp_missing_names() {
        let info = br"\sv_referencedPaks\1 -2 3 4\sv_referencedPakNames\base/a base/b";
        assert_eq!(server_referenced_checksums(info), vec![1, -2]);
        assert_eq!(server_referenced_packages(info), vec![
            (1, "base/a".to_owned()), (-2, "base/b".to_owned()),
        ]);
        let malformed = br"\sv_referencedPaks\1 bad 3\sv_referencedPakNames\base/a base/b base/c";
        assert_eq!(server_referenced_packages(malformed), vec![
            (1, "base/a".to_owned()), (3, "base/c".to_owned()),
        ]);
        assert!(server_referenced_checksums(b"").is_empty());
    }

    fn server_info(fields: &str) -> jka_protocol::ServerInfo {
        let mut packet = b"\xff\xff\xff\xffinfoResponse\n".to_vec();
        packet.extend_from_slice(format!("\\challenge\\dltest\\protocol\\26{fields}").as_bytes());
        jka_protocol::parse_info_response(&packet, "dltest").unwrap()
    }

    #[test]
    fn tayst_http_numeric_port_uses_game_server_host() {
        let info = server_info("\\mvhttp\\18200");
        let server: SocketAddr = "203.0.113.7:29070".parse().unwrap();
        assert_eq!(advertised_http_base(&info, server).as_deref(), Some("http://203.0.113.7:18200"));
    }

    #[test]
    fn tayst_http_external_root_is_preserved() {
        let info = server_info("\\mvhttpurl\\http://downloads.example.org/jka/");
        let server: SocketAddr = "203.0.113.7:29070".parse().unwrap();
        assert_eq!(
            advertised_http_base(&info, server).as_deref(),
            Some("http://downloads.example.org/jka")
        );
    }

    #[test]
    fn tayst_http_mvhttp_takes_priority_over_compatibility_key() {
        let info = server_info("\\mvhttp\\18200\\sv_httpServerPort\\19000");
        let server: SocketAddr = "203.0.113.7:29070".parse().unwrap();
        assert_eq!(
            advertised_http_base(&info, server).as_deref(),
            Some("http://203.0.113.7:18200")
        );
    }

    #[test]
    fn direct_http_server_port_key_remains_supported_for_compatibility() {
        let info = server_info("\\sv_httpServerPort\\18200");
        let server: SocketAddr = "203.0.113.7:29070".parse().unwrap();
        assert_eq!(
            advertised_http_base(&info, server).as_deref(),
            Some("http://203.0.113.7:18200")
        );
    }

    #[test]
    fn jk2_downloads_use_the_jk2_write_root_and_never_jka_or_cd() {
        let base = Path::new("/game/jka/base");
        let roots = jka_assets::pk3::FilesystemRoots {
            jk2basepath: Some("/games/jk2".into()),
            jk2cdpath: Some("/disc/jk2".into()),
            active_jk2: Some(2),
            ..Default::default()
        };
        assert_eq!(download_root_for(base, &roots), PathBuf::from("/games/jk2"));
        let roots = jka_assets::pk3::FilesystemRoots {
            jk2homepath: Some("/user/jk2".into()), ..roots
        };
        assert_eq!(download_root_for(base, &roots), PathBuf::from("/user/jk2"));
        let roots = jka_assets::pk3::FilesystemRoots {
            active_jk2: None, homepath: Some("/user/jka".into()), ..roots
        };
        assert_eq!(download_root_for(base, &roots), PathBuf::from("/user/jka"));
        // A forcegame write override must not redirect server package writes
        // or silently bypass the homepath used by downloaded PK3s.
        let forced = jka_assets::pk3::FilesystemRoots {
            forcegame: Some("test".into()), jk2forcegame: Some("jk2-test".into()),
            ..roots.clone()
        };
        assert_eq!(download_root_for(base, &forced), PathBuf::from("/user/jka"));
        let jk2_forced = jka_assets::pk3::FilesystemRoots {
            active_jk2: Some(2), ..forced
        };
        assert_eq!(download_root_for(base, &jk2_forced), PathBuf::from("/user/jk2"));
    }

    #[test]
    fn stock_packages_and_udp_policy_follow_each_game() {
        assert!(is_stock_assets("assets5", true));
        assert!(is_stock_assets("assetsmv", true));
        assert!(!is_stock_assets("assets3", true));
        assert!(is_stock_assets("assets3", false));
        assert!(!is_stock_assets("assets5", false));
        assert!(!server_allows_udp(b"", true));
        assert!(server_allows_udp(b"", false));
        assert!(server_allows_udp(br"\sv_allowDownload\1", true));
        assert!(!server_allows_udp(br"\sv_allowDownload\0", false));
    }

    #[test]
    fn taystjk_server_download_gate_and_available_transports() {
        // Retail base JKA: the server has referenced extra map PK3s but
        // explicitly disables downloads (and does not advertise HTTP).
        let retail = br"\sv_allowDownload\0";
        assert!(server_disallows_downloads(retail));
        assert!(server_disallows_downloads(br"\sv_allowDownload\0\sv_httpDownloads\0"));
        assert_eq!(available_download_transports(retail, false, false, true, true), (false, false));
        assert_eq!(available_download_transports(retail, false, true, true, true), (false, false));
        // An explicitly enabled HTTP path is independent of disabled UDP.
        let http_only = br"\sv_allowDownload\0\sv_httpDownloads\1";
        assert!(!server_disallows_downloads(http_only));
        assert_eq!(available_download_transports(http_only, false, true, true, true), (true, false));
        assert_eq!(available_download_transports(http_only, false, false, true, true), (false, false));
        // Legacy UDP is offered when enabled by the server.
        let udp = br"\sv_allowDownload\1\sv_httpDownloads\0";
        assert!(!server_disallows_downloads(udp));
        assert_eq!(available_download_transports(udp, false, false, true, true), (false, true));
        assert_eq!(available_download_transports(udp, false, false, true, false), (false, false));
        // TaystJK intentionally does NOT interpret absent cvars as refusal.
        assert!(!server_disallows_downloads(b""));
        assert_eq!(available_download_transports(b"", false, false, false, true), (false, true));
        // JK2's legacy path still needs an explicit server approval.
        assert_eq!(available_download_transports(b"", true, false, true, true), (false, false));
        assert_eq!(available_download_transports(br"\sv_allowDownload\1", true, false, true, true), (false, true));
        // Client download settings must still be respected.
        assert_eq!(available_download_transports(udp, false, true, false, false), (false, false));
    }

    #[test]
    fn dropped_http_download_continues_where_it_stopped() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for reply in [
                "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n01234",
                "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\n\r\n56789",
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") { reader.read_line(&mut request).unwrap(); }
                requests.push(request);
                reader.into_inner().write_all(reply.as_bytes()).unwrap();
            }
            requests
        });
        let path = std::env::temp_dir().join(format!("dinurdojk-http-resume-{}.tmp", std::process::id()));
        let (tx, _rx) = std::sync::mpsc::channel();
        let result = http_fetch_file(&format!("http://127.0.0.1:{port}/base/map.pk3"), &path, &tx);
        let bytes = fs::read(&path);
        let _ = fs::remove_file(&path);
        result.unwrap();
        assert_eq!(bytes.unwrap(), b"0123456789");
        let requests = server.join().unwrap();
        assert!(!requests[0].contains("Range:"));
        assert!(requests[1].contains("Range: bytes=5-\r\n"));
    }

    #[test]
    fn content_range_gives_the_first_byte_and_size() {
        assert_eq!(parse_content_range("bytes 5-9/10"), Some((5, Some(10))));
        assert_eq!(parse_content_range("bytes 5-9/*"), Some((5, None)));
        assert_eq!(parse_content_range("bytes */10"), None);
        assert_eq!(parse_content_range("items 5-9/10"), None);
    }

    #[test]
    fn http_url_parser_accepts_bracketed_ipv6() {
        assert_eq!(
            parse_http_url("http://[2001:db8::1]:18200/base/maps.pk3").unwrap(),
            ("2001:db8::1".to_owned(), 18200, "/base/maps.pk3".to_owned())
        );
    }
}
