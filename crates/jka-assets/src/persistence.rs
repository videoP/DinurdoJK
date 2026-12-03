//! Same-directory replacement for mutable files.
use std::{fs, path::Path};

/// Replace a mutable file using a uniquely reserved sibling; optionally sync file data.
pub fn replace_bytes(path: &Path, bytes: &[u8], durable: bool) -> std::io::Result<()> {
    use std::{io::{Error, ErrorKind, Write}, sync::atomic::{AtomicU64, Ordering}};
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    for _ in 0..64 {
        let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), serial));
        let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        let written = file.write_all(bytes).and_then(|()| {
            if durable { file.sync_all() } else { Ok(()) }
        });
        drop(file);
        // std::fs::rename replaces an existing file on Windows and Unix.
        // Never remove the destination as a fallback for a failed replacement.
        let result = written.and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        return result;
    }
    Err(Error::new(ErrorKind::AlreadyExists, "could not reserve a unique temporary file"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_preserves_complete_files_and_cleans_failed_temps() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("djk-wp11-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("preferences.json");
        replace_bytes(&path, b"old", true).unwrap();
        replace_bytes(&path, b"new", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");

        let a = vec![1u8; 8192];
        let b = vec![2u8; 8192];
        std::thread::scope(|scope| {
            let first = scope.spawn(|| replace_bytes(&path, &a, false));
            let second = scope.spawn(|| replace_bytes(&path, &b, false));
            let first = first.join().unwrap();
            let second = second.join().unwrap();
            // Some Windows sharing modes can reject one concurrent replacement.
            assert!(first.is_ok() || second.is_ok());
        });
        let final_bytes = fs::read(&path).unwrap();
        assert!(final_bytes == a || final_bytes == b);

        let blocked = root.join("blocked.json");
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join("keep"), b"untouched").unwrap();
        assert!(replace_bytes(&blocked, b"do not replace a directory", true).is_err());
        assert_eq!(fs::read(blocked.join("keep")).unwrap(), b"untouched");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(&root).unwrap();
    }
}
