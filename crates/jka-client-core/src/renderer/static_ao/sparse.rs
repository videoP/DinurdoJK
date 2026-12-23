//! Progressive, strength-independent BSP AO cache.
//!
//! Adapted from the Patch20 sparse-AO stage-1 cache: tiles store raw R8
//! *occlusion* (0 = neutral) and fully neutral tiles are omitted. Unlike that
//! prototype, each page also records which tiles were baked, so a partial
//! (player-nearest-first) bake persists and resumes instead of restarting.
//! Strength is applied when compositing, never stored.
use crate::renderer::{scene, StaticAoJobKey};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// File layout: this magic, uncompressed, then one raw deflate stream holding
/// the body written by `write_cache` (smooth R8 occlusion deflates well).
const MAGIC: &[u8; 8] = b"DJKAOT02";
// Bound allocations on malformed caches.
const MAX_DIM: u32 = 16384;
const MAX_PAYLOAD: usize = 512 * 1024 * 1024;

#[derive(Debug)]
pub(in crate::renderer) struct SparseAoPage {
    pub(in crate::renderer) width: u32,
    pub(in crate::renderer) height: u32,
    /// Tile edge in page texels (the bake tile, 32 base luxels x scale).
    pub(in crate::renderer) span: u32,
    /// Row-major per-tile "baked" flags.
    done: Vec<bool>,
    /// (tile x, tile y) -> occlusion bytes, clipped at page edges. Only tiles
    /// with at least one occluded texel are stored.
    tiles: BTreeMap<(u32, u32), Vec<u8>>,
}

impl SparseAoPage {
    pub(in crate::renderer) fn new(width: u32, height: u32, span: u32) -> io::Result<Self> {
        if width == 0 || height == 0 || width > MAX_DIM || height > MAX_DIM || span == 0 {
            return Err(invalid("invalid sparse AO page dimensions"));
        }
        let count = (width.div_ceil(span) * height.div_ceil(span)) as usize;
        Ok(Self { width, height, span, done: vec![false; count], tiles: BTreeMap::new() })
    }

    pub(in crate::renderer) fn tiles_x(&self) -> u32 {
        self.width.div_ceil(self.span)
    }

    pub(in crate::renderer) fn tiles_y(&self) -> u32 {
        self.height.div_ceil(self.span)
    }

    fn tile_index(&self, tx: u32, ty: u32) -> Option<usize> {
        (tx < self.tiles_x() && ty < self.tiles_y())
            .then(|| (ty * self.tiles_x() + tx) as usize)
    }

    pub(in crate::renderer) fn extent(&self, tx: u32, ty: u32) -> Option<(u32, u32)> {
        self.tile_index(tx, ty)?;
        let x = tx * self.span;
        let y = ty * self.span;
        Some((self.span.min(self.width - x), self.span.min(self.height - y)))
    }

    pub(in crate::renderer) fn is_done(&self, tx: u32, ty: u32) -> bool {
        self.tile_index(tx, ty).is_some_and(|i| self.done[i])
    }

    pub(in crate::renderer) fn done_count(&self) -> usize {
        self.done.iter().filter(|&&d| d).count()
    }

    /// Mark a tile baked with its occlusion bytes (tile extent, row-major).
    pub(in crate::renderer) fn store_tile(&mut self, tx: u32, ty: u32, occlusion: Vec<u8>) {
        let (Some(index), Some((w, h))) = (self.tile_index(tx, ty), self.extent(tx, ty)) else {
            return;
        };
        if occlusion.len() != (w * h) as usize {
            return;
        }
        self.done[index] = true;
        if occlusion.iter().any(|&v| v != 0) {
            self.tiles.insert((tx, ty), occlusion);
        } else {
            self.tiles.remove(&(tx, ty));
        }
    }

    /// Stored (non-neutral) tiles: ((tile x, tile y), occlusion bytes).
    pub(in crate::renderer) fn stored_tiles(&self) -> impl Iterator<Item = (&(u32, u32), &Vec<u8>)> {
        self.tiles.iter()
    }
}

/// One map/settings key: raw vertex visibility plus sparse lightmap occlusion.
pub(in crate::renderer) struct SparseAoCache {
    /// Every covered tile and the vertex AO are baked.
    pub(in crate::renderer) complete: bool,
    /// Raw (strength-independent) LIGHTMAP_BY_VERTEX visibility, once baked.
    pub(in crate::renderer) vertex: Option<Vec<u8>>,
    pub(in crate::renderer) pages: Vec<SparseAoPage>,
}

impl SparseAoCache {
    pub(in crate::renderer) fn empty(span: u32, dims: &[[u32; 2]]) -> io::Result<Self> {
        Ok(Self {
            complete: false,
            vertex: None,
            pages: dims.iter().map(|&[w, h]| SparseAoPage::new(w, h, span)).collect::<io::Result<_>>()?,
        })
    }
}

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn put(w: &mut impl Write, n: u32) -> io::Result<()> {
    w.write_all(&n.to_le_bytes())
}
fn get(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

pub(in crate::renderer) fn write_cache(mut out: impl Write, cache: &SparseAoCache) -> io::Result<()> {
    out.write_all(MAGIC)?;
    let mut w = flate2::write::DeflateEncoder::new(out, flate2::Compression::default());
    put(&mut w, u32::from(cache.complete))?;
    match &cache.vertex {
        Some(values) => {
            put(&mut w, 1)?;
            put(&mut w, u32::try_from(values.len()).map_err(|_| invalid("AO vertex count"))?)?;
            w.write_all(values)?;
        }
        None => put(&mut w, 0)?,
    }
    put(&mut w, u32::try_from(cache.pages.len()).map_err(|_| invalid("AO page count"))?)?;
    for page in &cache.pages {
        put(&mut w, page.width)?;
        put(&mut w, page.height)?;
        put(&mut w, page.span)?;
        let mut bits = vec![0u8; page.done.len().div_ceil(8)];
        for (i, _) in page.done.iter().enumerate().filter(|(_, &d)| d) {
            bits[i / 8] |= 1 << (i % 8);
        }
        w.write_all(&bits)?;
        put(&mut w, page.tiles.len() as u32)?;
        for (&(x, y), data) in &page.tiles {
            put(&mut w, x)?;
            put(&mut w, y)?;
            w.write_all(data)?;
        }
    }
    w.finish()?;
    Ok(())
}

pub(in crate::renderer) fn read_cache(
    mut input: impl Read,
    span: u32,
    expected: &[[u32; 2]],
    vertex_count: usize,
) -> io::Result<SparseAoCache> {
    let mut magic = [0; 8];
    input.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(invalid("AO cache magic"));
    }
    let mut r = flate2::read::DeflateDecoder::new(input);
    let complete = get(&mut r)? != 0;
    let vertex = match get(&mut r)? {
        0 => None,
        _ => {
            if get(&mut r)? as usize != vertex_count {
                return Err(invalid("AO vertex count changed"));
            }
            let mut values = vec![0; vertex_count];
            r.read_exact(&mut values)?;
            Some(values)
        }
    };
    if get(&mut r)? as usize != expected.len() {
        return Err(invalid("AO page count changed"));
    }
    let mut pages = Vec::with_capacity(expected.len());
    let mut total = 0usize;
    for &[w, h] in expected {
        if get(&mut r)? != w || get(&mut r)? != h || get(&mut r)? != span {
            return Err(invalid("AO cache dimensions changed"));
        }
        let mut page = SparseAoPage::new(w, h, span)?;
        let mut bits = vec![0u8; page.done.len().div_ceil(8)];
        r.read_exact(&mut bits)?;
        for (i, done) in page.done.iter_mut().enumerate() {
            *done = bits[i / 8] & (1 << (i % 8)) != 0;
        }
        let count = get(&mut r)? as usize;
        if count > page.done.len() {
            return Err(invalid("AO tile count"));
        }
        for _ in 0..count {
            let x = get(&mut r)?;
            let y = get(&mut r)?;
            let (tw, th) = page.extent(x, y).ok_or_else(|| invalid("AO tile outside page"))?;
            let n = (tw * th) as usize;
            total = total.checked_add(n).ok_or_else(|| invalid("AO payload overflow"))?;
            if total > MAX_PAYLOAD || page.tiles.contains_key(&(x, y)) || !page.is_done(x, y) {
                return Err(invalid("AO cache budget, duplicate or unbaked tile"));
            }
            let mut bytes = vec![0; n];
            r.read_exact(&mut bytes)?;
            if bytes.iter().all(|&v| v == 0) {
                return Err(invalid("neutral tile must be omitted"));
            }
            page.tiles.insert((x, y), bytes);
        }
        pages.push(page);
    }
    let mut extra = [0];
    if r.read(&mut extra)? != 0 {
        return Err(invalid("trailing AO cache data"));
    }
    Ok(SparseAoCache { complete, vertex, pages })
}

/// One file per map/quality key. Strength is deliberately not part of it.
pub(in crate::renderer) fn cache_path(cache: &scene::StaticBspAoCacheInfo, key: StaticAoJobKey) -> PathBuf {
    let safe_name = cache_file_map_name(cache);
    // The atlas layout version is part of the name: a layout change
    // invalidates every texel address in the file.
    let density = format!("atlas{}-{}u", super::atlas::ATLAS_LAYOUT_VERSION, key.texel);
    cache.directory.join(format!(
        "{safe_name}-{:016x}-v{}-{}s-{density}-{}range.aot1",
        cache.map_hash, cache.version, key.samples, key.range
    ))
}

fn cache_file_map_name(cache: &scene::StaticBspAoCacheInfo) -> String {
    cache
        .map_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect()
}

/// Delete this map's caches from other BSP contents or cache versions: they
/// can never load again unless the old BSP comes back. Files of the current
/// hash and version (every quality/density variant) are kept. Only names of
/// the exact `cache_path` shape `{map}-{16 hex}-v{n}-...aot1` are touched,
/// so a map whose name merely starts with this one is left alone.
pub(in crate::renderer) fn prune_stale(cache: &scene::StaticBspAoCacheInfo) {
    let Ok(entries) = std::fs::read_dir(&cache.directory) else {
        return;
    };
    let prefix = format!("{}-", cache_file_map_name(cache));
    let current = format!("{:016x}-v{}-", cache.map_hash, cache.version);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(rest) = name.strip_prefix(&prefix) else { continue };
        if !name.ends_with(".aot1") || rest.starts_with(&current) {
            continue;
        }
        let bytes = rest.as_bytes();
        let shaped = bytes.len() > 19
            && bytes[..16].iter().all(u8::is_ascii_hexdigit)
            && bytes[16..18] == *b"-v"
            && bytes[18].is_ascii_digit();
        if !shaped {
            continue;
        }
        let path = entry.path();
        if std::fs::remove_file(&path).is_ok() {
            crate::logging::write_line_with_path(
                crate::logging::Level::Info,
                format_args!("Static BSP AO: removed stale cache {}", path.display()),
                path.clone(),
            );
        }
    }
}

pub(in crate::renderer) fn load(
    path: &Path,
    span: u32,
    expected: &[[u32; 2]],
    vertex_count: usize,
) -> Option<SparseAoCache> {
    let file = io::BufReader::new(std::fs::File::open(path).ok()?);
    match read_cache(file, span, expected, vertex_count) {
        Ok(cache) => Some(cache),
        Err(error) => {
            eprintln!("Static BSP AO: ignoring cache {}: {error}", path.display());
            None
        }
    }
}

/// Temporary file + rename, so an interrupted write never leaves a torn cache.
pub(in crate::renderer) fn save(path: &Path, cache: &SparseAoCache) {
    let tmp = path.with_extension(format!("aot1.{}.tmp", std::process::id()));
    let result = (|| -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = io::BufWriter::new(std::fs::File::create(&tmp)?);
        write_cache(&mut file, cache)?;
        file.flush()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&tmp);
        crate::logging::write_line_with_path(
            crate::logging::Level::Error,
            format_args!("Static BSP AO: could not write cache {}: {error}", path.display()),
            path.to_path_buf(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_progress_and_neutral_tiles_roundtrip() {
        let mut page = SparseAoPage::new(130, 129, 128).unwrap();
        page.store_tile(0, 0, vec![0; 128 * 128]); // baked, neutral: not stored
        page.store_tile(1, 1, vec![7, 0]); // tile (1,1) is 2x1
        assert_eq!(page.tiles.len(), 1);
        assert_eq!(page.done_count(), 2);
        let cache = SparseAoCache { complete: false, vertex: Some(vec![9, 255]), pages: vec![page] };
        let mut data = vec![];
        write_cache(&mut data, &cache).unwrap();
        let back = read_cache(&data[..], 128, &[[130, 129]], 2).unwrap();
        assert!(!back.complete);
        assert_eq!(back.vertex.as_deref(), Some(&[9u8, 255][..]));
        let page = &back.pages[0];
        assert!(page.is_done(0, 0) && page.is_done(1, 1) && !page.is_done(1, 0));
        assert_eq!(page.stored_tiles().map(|(&k, v)| (k, v.clone())).collect::<Vec<_>>(), vec![((1, 1), vec![7, 0])]);
        let blocks = page.hardware_blocks(64, 64).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!((blocks[0].x, blocks[0].y, blocks[0].width, blocks[0].height), (128, 128, 2, 1));
        assert_eq!(blocks[0].bytes, vec![7, 0]);
        assert!(data.starts_with(MAGIC));
        assert!(read_cache(&data[..data.len() / 2], 128, &[[130, 129]], 2).is_err());
        assert!(read_cache(&data[..], 64, &[[130, 129]], 2).is_err());
    }
}
