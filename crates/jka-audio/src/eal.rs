//! Creative EAGLE Environmental Audio Library (.eal) RIFF reader.
//!
//! EAXManager/EalMan-compatible authored map parsing. Audio DSP is implemented
//! in the per-source `eal_native` scene and remains optional at runtime.
//!
//! Important: the EAGLE BSP is *not* the Quake 3 map BSP. Its split-plane
//! tolerance is -1.0 JKA world unit, following EalMan's observed EaxMan rule.

pub(crate) mod authored;

const MAX_EAL_BYTES: usize = 16 * 1024 * 1024;
const MAX_ITEMS: usize = 65_536;
const MAX_NODES: usize = 1_000_000;

#[derive(Clone, Debug)]
pub struct EalPreset {
    pub name: String,
    /// Raw, little-endian 4-byte EAX fields. EAX v2 has 14 fields and EAX v3
    /// (used by Jedi Academy's EaxMan v3) has 28 fields. Keep all parameters;
    /// don't silently approximate an EAX3 preset as an EAX2 preset.
    pub eax_words: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Split {
    base: [f32; 3],
    normal: [f32; 3],
    front: u32,
    back: u32,
}

#[derive(Clone, Copy, Debug)]
struct Zone {
    environment_index: i32,
}

/// One EalMan diffraction box (`DiffractionBox`), in JKA coordinates.
#[derive(Clone, Copy, Debug)]
pub struct EalDiffractionBox {
    /// The zone (environment index) it bends sound within.
    pub zone: i32,
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct EalAperture {
    pub preset: i32,
    pub a: [f32; 3],
    pub b: [f32; 3],
}

/// One face of a cell of the .eal tree, in JKA coordinates: a convex polygon
/// on one of its split planes, with the normal pointing out of the cell.
#[derive(Clone, Debug)]
pub struct EalFace {
    pub points: Vec<[f32; 3]>,
    pub outward: [f32; 3],
}

/// One leaf of the .eal tree as the shape it covers: the space every split
/// plane on the way to it leaves on its side (EalMan's front/back rule,
/// including its 1-unit tolerance), clipped to EalMan's +-32768 range.
#[derive(Clone, Debug)]
pub struct EalCell {
    pub cell: usize,
    /// The zone the obstacle table is indexed by (the environment index):
    /// -1 the default zone, -2 none.
    pub zone: i32,
    /// Its reverb preset (-1: the default).
    pub preset: i32,
    pub faces: Vec<EalFace>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EalObstruction {
    pub level_mb: i32,
    pub lf_ratio: f32,
    pub room_ratio: f32,
    pub obstructs: bool,
}

impl EalObstruction {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != 16 {
            return Err("invalid EAL obstacle size".into());
        }
        Ok(Self {
            level_mb: signed(bytes, 0)?,
            lf_ratio: scalar(bytes, 4)?,
            room_ratio: scalar(bytes, 8)?,
            obstructs: number(bytes, 12)? == 1,
        })
    }
}

pub struct EalSourceAcoustics {
    pub obstruction: EalObstruction,
    pub index: i32,
}

#[derive(Clone, Debug)]
pub struct EalMap {
    raw: std::sync::Arc<[u8]>,
    pub version: (u32, u32),
    pub default: EalPreset,
    pub environments: Vec<EalPreset>,
    pub geometry_sets: Vec<String>,
    mapped_ids: Vec<i32>,
    nodes: Vec<Split>,
    zones: Vec<Zone>,
    start: u32,
    matrix: Vec<i32>,
    obstacles: Vec<EalObstruction>,
    default_obstacle: EalObstruction,
    pub diffraction_boxes: Vec<EalDiffractionBox>,
    /// Paired authored ApertureNa/b instances, JKA coordinates.
    pub apertures: Vec<EalAperture>,
}

/// A zone result is a reference to the actual EAX preset, not an approximation
/// using BSP contents/fog, and has the same -1 default ID as EAXManager.
#[derive(Clone, Copy, Debug)]
pub struct EnvironmentAt<'a> {
    pub id: i32,
    /// The leaf (cell) of the tree.
    pub zone_index: usize,
    /// The zone the obstacle table is indexed by: -1 default, -2 none.
    pub environment: i32,
    pub preset: &'a EalPreset,
}

fn number(b: &[u8], at: usize) -> Result<u32, String> {
    let range = b
        .get(at..at.checked_add(4).ok_or("EAL offset overflow")?)
        .ok_or_else(|| "truncated EAL integer".to_owned())?;
    Ok(u32::from_le_bytes(
        range.try_into().expect("exact four bytes"),
    ))
}
fn scalar(b: &[u8], at: usize) -> Result<f32, String> {
    let result = f32::from_bits(number(b, at)?);
    if !result.is_finite() {
        return Err("non-finite EAL coordinate".into());
    }
    Ok(result)
}
fn signed(b: &[u8], at: usize) -> Result<i32, String> {
    Ok(number(b, at)? as i32)
}
fn limit_count(count: usize, cap: usize) -> Result<usize, String> {
    if count > cap {
        return Err(format!("EAL array too large ({count})"));
    }
    Ok(count)
}
fn name(b: &[u8]) -> String {
    String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or_default()).into_owned()
}

// Some EAGLE exports (notably UT's DM-Morbias][) understate both gema and
// enclosing LIST/RIFF lengths. Derive only geometry's size from bounded counts;
// never allow the recovery to extend beyond the actual asset buffer.
fn geometry_size(bytes: &[u8]) -> Result<usize, String> {
    let sources = limit_count(number(bytes, 0)? as usize, MAX_ITEMS)?;
    let environments = limit_count(number(bytes, 4)? as usize, MAX_ITEMS)?;
    let nodes = limit_count(number(bytes, 12)? as usize, MAX_NODES)?;
    let leaves = limit_count(number(bytes, 16)? as usize, MAX_NODES)?;
    let size = 20usize
        .checked_add(sources * 16)
        .and_then(|v| v.checked_add(environments * 8))
        .and_then(|v| {
            (environments + 1)
                .checked_mul(environments + 1)
                .and_then(|n| n.checked_mul(4))
                .and_then(|n| v.checked_add(n))
        })
        .and_then(|v| v.checked_add(nodes * 44))
        .and_then(|v| v.checked_add(leaves * 8))
        .ok_or("EAL geometry size overflow")?;
    let boxes = limit_count(number(bytes, size)? as usize, MAX_ITEMS)?;
    let size = size
        .checked_add(4 + boxes * 28)
        .ok_or("EAL geometry size overflow")?;
    if size > bytes.len() {
        return Err("truncated EAL geometry".into());
    }
    Ok(size)
}
fn effective_chunk_size(tag: &[u8], declared: usize, available: &[u8]) -> Result<usize, String> {
    if tag == b"gema" {
        return Ok(declared.max(geometry_size(available)?));
    }
    if tag == b"LIST" && available.get(..4) == Some(b"gemp") {
        let mut at = 4usize;
        while at < declared {
            let header = available
                .get(at..at.checked_add(8).ok_or("EAL LIST overflow")?)
                .ok_or("short EAL LIST")?;
            let length = number(header, 4)? as usize;
            let payload = at + 8;
            if &header[..4] == b"gema" {
                let size = length.max(geometry_size(&available[payload..])?);
                return Ok(declared.max(
                    payload
                        .checked_add(size + (size & 1))
                        .ok_or("EAL LIST overflow")?,
                ));
            }
            at = payload
                .checked_add(length + (length & 1))
                .ok_or("EAL LIST overflow")?;
        }
    }
    Ok(declared)
}

/// Visit only fully-contained RIFF/LIST chunks. Chunk sizes are untrusted;
/// offsets are range-checked before advancing. The odd-byte padding is part
/// of RIFF, not part of each chunk's payload.
fn chunks(
    mut bytes: &[u8],
    mut visit: impl FnMut(&[u8; 4], &[u8]) -> Result<(), String>,
) -> Result<(), String> {
    while !bytes.is_empty() {
        if bytes.len() < 8 {
            return Err("truncated EAL RIFF chunk header".into());
        }
        let tag: &[u8; 4] = bytes[..4].try_into().expect("four bytes");
        let len = effective_chunk_size(tag, number(bytes, 4)? as usize, &bytes[8..])?;
        let end = 8usize.checked_add(len).ok_or("EAL RIFF chunk overflow")?;
        if end > bytes.len() {
            return Err("truncated EAL RIFF chunk payload".into());
        }
        visit(tag, &bytes[8..end])?;
        let next = end
            .checked_add(len & 1)
            .ok_or("EAL chunk padding overflow")?;
        if next > bytes.len() {
            return Err("truncated EAL RIFF padding".into());
        }
        bytes = &bytes[next..];
    }
    Ok(())
}

fn parse_names(payload: &[u8], count: usize) -> Result<Vec<String>, String> {
    if payload.len() != count.checked_mul(32).ok_or("EAL name size overflow")? {
        return Err("EAL name count differs from nams size".into());
    }
    Ok(payload.chunks_exact(32).map(name).collect())
}

fn parse_presets(payload: &[u8], count: usize, stride: usize) -> Result<Vec<Vec<u32>>, String> {
    if payload.len()
        != count
            .checked_mul(stride)
            .ok_or("EAL preset size overflow")?
    {
        return Err("EAL preset count differs from lisp size".into());
    }
    Ok(payload
        .chunks_exact(stride)
        .map(|blob| {
            blob.chunks_exact(4)
                .map(|word| u32::from_le_bytes(word.try_into().expect("word")))
                .collect()
        })
        .collect())
}

type Geometry = (Vec<i32>, Vec<Split>, Vec<Zone>, u32, Vec<i32>, Vec<EalDiffractionBox>, Vec<(usize, [f32; 3])>);
fn parse_geometry(payload: &[u8]) -> Result<Geometry, String> {
    if payload.len() < 24 {
        return Err("short EAL gema".into());
    }
    let sources = limit_count(number(payload, 0)? as usize, MAX_ITEMS)?;
    let envs = limit_count(number(payload, 4)? as usize, MAX_ITEMS)?;
    let start = number(payload, 8)?;
    let node_count = limit_count(number(payload, 12)? as usize, MAX_NODES)?;
    let leaf_count = limit_count(number(payload, 16)? as usize, MAX_NODES)?;
    if envs == 0 || node_count == 0 || leaf_count == 0 || leaf_count != node_count + 1 {
        return Err("invalid EAL acoustic partition counts".into());
    }
    let mut at = 20usize;
    let mut take = |bytes: usize| -> Result<usize, String> {
        let old = at;
        at = at.checked_add(bytes).ok_or("EAL gema offset overflow")?;
        if at > payload.len() {
            return Err("truncated EAL gema".into());
        }
        Ok(old)
    };
    // Source IDs, source XYZ, environment IDs, diffraction index array,
    // obstacle matrix, inner BSP, outer BSP, diffraction boxes.
    let source_ids = take(sources.checked_mul(4).ok_or("EAL source IDs overflow")?)?;
    let source_xyz = take(sources.checked_mul(12).ok_or("EAL source positions overflow")?)?;
    let instances = (0..sources).filter_map(|i| {
        let at = source_xyz + i * 12;
        Some((number(payload, source_ids + i * 4).ok()? as usize,
            [scalar(payload, at).ok()?, scalar(payload, at + 8).ok()?, scalar(payload, at + 4).ok()?]))
    }).collect::<Vec<_>>();
    let ids_start = take(envs.checked_mul(4).ok_or("EAL IDs size overflow")?)?;
    let mapped_ids = (0..envs)
        .map(|i| signed(payload, ids_start + i * 4))
        .collect::<Result<Vec<_>, _>>()?;
    take(envs.checked_mul(4).ok_or("EAL diffraction size overflow")?)?;
    let matrix_count = (envs + 1)
        .checked_mul(envs + 1)
        .ok_or("EAL matrix overflow")?;
    let matrix_start = take(
        matrix_count
            .checked_mul(4)
            .ok_or("EAL matrix size overflow")?,
    )?;
    let matrix = (0..matrix_count)
        .map(|i| signed(payload, matrix_start + i * 4))
        .collect::<Result<Vec<_>, _>>()?;
    let nodes_start = take(node_count.checked_mul(44).ok_or("EAL tree size overflow")?)?;
    let mut nodes = Vec::with_capacity(node_count);
    for i in 0..node_count {
        let at = nodes_start + i * 44;
        nodes.push(Split {
            base: [
                scalar(payload, at)?,
                scalar(payload, at + 4)?,
                scalar(payload, at + 8)?,
            ],
            normal: [
                scalar(payload, at + 12)?,
                scalar(payload, at + 16)?,
                scalar(payload, at + 20)?,
            ],
            front: number(payload, at + 24)?,
            back: number(payload, at + 28)?,
        });
    }
    let leaves_start = take(leaf_count.checked_mul(8).ok_or("EAL leaf size overflow")?)?;
    let mut zones = Vec::with_capacity(leaf_count);
    for i in 0..leaf_count {
        let idx = signed(payload, leaves_start + i * 8 + 4)?;
        if idx < -2 || (idx >= 0 && idx as usize >= envs) {
            return Err("invalid EAL zone environment index".into());
        }
        zones.push(Zone {
            environment_index: idx,
        });
    }
    let boxes_start = take(4)?;
    let boxes = limit_count(number(payload, boxes_start)? as usize, MAX_ITEMS)?;
    let boxes_at = take(boxes.checked_mul(28).ok_or("EAL boxes size overflow")?)?;
    // EalMan DiffractionBox: subspace (zone) id, then min and max in EAGLE
    // space (X right, Y up, Z depth), stored here in JKA space.
    let diffraction_boxes = (0..boxes)
        .map(|i| {
            let at = boxes_at + i * 28;
            let point = |at: usize| -> Result<[f32; 3], String> {
                Ok([scalar(payload, at)?, scalar(payload, at + 8)?, scalar(payload, at + 4)?])
            };
            Ok(EalDiffractionBox { zone: signed(payload, at)?, mins: point(at + 4)?, maxs: point(at + 16)? })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if at != payload.len() {
        // EalMan accepts malformed geometry-size declarations in historical
        // files. We accept trailing bytes, but never read beyond the buffer.
    }
    let valid = |idx: u32| {
        if idx & 0x8000_0000 != 0 {
            ((idx & 0x7fff_ffff) as usize) < leaf_count
        } else {
            (idx as usize) < node_count
        }
    };
    if !valid(start)
        || nodes
            .iter()
            .any(|node| !valid(node.front) || !valid(node.back))
    {
        return Err("invalid EAL spatial-tree child index".into());
    }
    // Reject cycles at load time instead of doing up to a million iterations
    // every frame for a corrupt mod asset. Also bound authored tree depth.
    let mut marks = vec![0u8; nodes.len()];
    let mut pending = vec![(start, false, 0usize)];
    while let Some((child, leaving, depth)) = pending.pop() {
        if child & 0x8000_0000 != 0 {
            continue;
        }
        let index = child as usize;
        if leaving {
            marks[index] = 2;
            continue;
        }
        if marks[index] == 1 {
            return Err("cyclic EAL spatial tree".into());
        }
        if marks[index] == 2 {
            continue;
        }
        if depth >= 1024 {
            return Err("EAL spatial tree too deep".into());
        }
        marks[index] = 1;
        pending.push((child, true, depth));
        pending.push((nodes[index].back, false, depth + 1));
        pending.push((nodes[index].front, false, depth + 1));
    }
    Ok((mapped_ids, nodes, zones, start, matrix, diffraction_boxes, instances))
}

/// The polygon of plane `i` (keep `n . p >= d`) inside every other half
/// space, in f64; empty when the plane does not bound the cell.
fn cell_face(planes: &[([f64; 3], f64)], i: usize) -> Vec<[f64; 3]> {
    let (n, d) = planes[i];
    let origin = n.map(|c| c * d);
    let helper = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let unit = |v: [f64; 3]| { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); v.map(|c| c / l) };
    let u = unit(cross(n, helper));
    let v = cross(n, u);
    const SIZE: f64 = 1.0e6;
    let mut polygon: Vec<[f64; 3]> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(a, b)| std::array::from_fn(|k| origin[k] + (u[k] * a + v[k] * b) * SIZE))
        .collect();
    for (j, &(m, e)) in planes.iter().enumerate() {
        if j == i || polygon.len() < 3 { continue; }
        let side = |p: &[f64; 3]| m[0] * p[0] + m[1] * p[1] + m[2] * p[2] - e;
        let mut clipped = Vec::with_capacity(polygon.len() + 1);
        for k in 0..polygon.len() {
            let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
            let (sa, sb) = (side(&a), side(&b));
            if sa >= 0.0 { clipped.push(a); }
            if (sa >= 0.0) != (sb >= 0.0) {
                let t = sa / (sa - sb);
                clipped.push(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t));
            }
        }
        polygon = clipped;
    }
    if polygon.len() < 3 { return Vec::new(); }
    // Drop a sliver (a plane touching the cell only along an edge).
    let mut area = [0.0f64; 3];
    for k in 1..polygon.len() - 1 {
        let a: [f64; 3] = std::array::from_fn(|c| polygon[k][c] - polygon[0][c]);
        let b: [f64; 3] = std::array::from_fn(|c| polygon[k + 1][c] - polygon[0][c]);
        let x = cross(a, b);
        for c in 0..3 { area[c] += x[c]; }
    }
    if (area[0] * area[0] + area[1] * area[1] + area[2] * area[2]).sqrt() < 1.0 { return Vec::new(); }
    polygon
}

impl EalMap {
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > MAX_EAL_BYTES {
            return Err("EAL file exceeds 16 MiB limit".into());
        }
        if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"eal " {
            return Err("not a Creative EAGLE RIFF/eal file".into());
        }
        let mut riff_end = 8usize
            .checked_add(number(data, 4)? as usize)
            .ok_or("EAL RIFF overflow")?;
        if riff_end > data.len() || riff_end < 12 {
            return Err("invalid EAL RIFF size".into());
        }
        let mut at = 12usize;
        while at < riff_end {
            let header = data
                .get(at..at.checked_add(8).ok_or("EAL RIFF overflow")?)
                .ok_or("short EAL RIFF chunk")?;
            let declared = number(header, 4)? as usize;
            let size = effective_chunk_size(&header[..4], declared, &data[at + 8..])?;
            riff_end = riff_end
                .checked_add(size - declared)
                .ok_or("EAL RIFF overflow")?;
            if riff_end > data.len() {
                return Err("truncated EAL RIFF geometry".into());
            }
            at = at
                .checked_add(8 + size + (size & 1))
                .ok_or("EAL RIFF overflow")?;
        }
        let mut major = None;
        let mut minor = None;
        let mut default_bytes = None;
        let mut names = None;
        let mut presets = None;
        let mut geometry_sets = Vec::new();
        let mut source_names = Vec::new();
        let mut geometry = None;
        let mut obstacles = Vec::new();
        let mut default_obstacle = EalObstruction::default();
        chunks(&data[12..riff_end], |tag, payload| {
            match tag {
                b"majv" => major = Some(number(payload, 0)?),
                b"minv" => minor = Some(number(payload, 0)?),
                b"denv" => default_bytes = Some(payload.to_vec()),
                b"dmat" => default_obstacle = EalObstruction::decode(payload)?,
                b"LIST" if payload.len() >= 4 && &payload[..4] == b"matp" => {
                    let mut count = None;
                    chunks(&payload[4..], |tag, content| {
                        match tag {
                            b"num " => {
                                count = Some(limit_count(number(content, 0)? as usize, MAX_ITEMS)?)
                            }
                            b"mata" => {
                                let n = count.ok_or("matp mata before num")?;
                                if content.len() != n * 16 {
                                    return Err("EAL material count mismatch".into());
                                }
                                obstacles = content
                                    .chunks_exact(16)
                                    .map(EalObstruction::decode)
                                    .collect::<Result<Vec<_>, _>>()?;
                            }
                            _ => (),
                        }
                        Ok(())
                    })?;
                }
                b"LIST" if payload.len() >= 4 && &payload[..4] == b"srcp" => {
                    let mut count = None;
                    chunks(&payload[4..], |tag, content| {
                        match tag {
                            b"num " => count = Some(limit_count(number(content, 0)? as usize, MAX_ITEMS)?),
                            b"nams" => {
                                // Optional guidance: malformed tags must not disable EAL.
                                if let Some(n) = count { source_names = parse_names(content, n).unwrap_or_default(); }
                            }
                            _ => (),
                        }
                        Ok(())
                    })?;
                }
                b"LIST" if payload.len() >= 4 && &payload[..4] == b"envp" => {
                    let mut count = None;
                    chunks(&payload[4..], |tag, content| {
                        match tag {
                            b"num " => {
                                count = Some(limit_count(number(content, 0)? as usize, MAX_ITEMS)?)
                            }
                            b"nams" => {
                                names = Some(parse_names(
                                    content,
                                    count.ok_or("envp nams before num")?,
                                )?)
                            }
                            b"lisp" => presets = Some(content.to_vec()),
                            _ => (),
                        }
                        Ok(())
                    })?;
                }
                b"LIST" if payload.len() >= 4 && &payload[..4] == b"gemp" => {
                    let mut count = None;
                    chunks(&payload[4..], |tag, content| {
                        match tag {
                            b"num " => {
                                count = Some(limit_count(number(content, 0)? as usize, MAX_ITEMS)?)
                            }
                            b"nams" => {
                                geometry_sets =
                                    parse_names(content, count.ok_or("gemp nams before num")?)?
                            }
                            b"gema" => geometry = Some(parse_geometry(content)?),
                            _ => (),
                        }
                        Ok(())
                    })?;
                }
                _ => (),
            }
            Ok(())
        })?;
        let version = (
            major.ok_or("EAL missing majv")?,
            minor.ok_or("EAL missing minv")?,
        );
        let stride = match version {
            (2, 1) => 56,
            (3, 0) => 112,
            _ => {
                return Err(format!(
                    "unsupported EAL version {}.{}",
                    version.0, version.1
                ))
            }
        };
        let default_bytes = default_bytes.ok_or("EAL missing default environment")?;
        let mut default_words = parse_presets(&default_bytes, 1, stride)?;
        let environment_names = names.ok_or("EAL missing environment names")?;
        let mut environment_words = parse_presets(
            &presets.ok_or("EAL missing lisp")?,
            environment_names.len(),
            stride,
        )?;
        let environments: Vec<EalPreset> = environment_names
            .into_iter()
            .zip(environment_words.drain(..))
            .map(|(name, eax_words)| EalPreset { name, eax_words })
            .collect();
        let (mapped_ids, nodes, zones, start, matrix, diffraction_boxes, instances) = geometry.ok_or("EAL missing geometry")?;
        if mapped_ids
            .iter()
            .any(|&id| id < -1 || (id >= 0 && id as usize >= environments.len()))
        {
            return Err("EAL geometry refers to undefined reverb preset".into());
        }
        if matrix
            .iter()
            .any(|&id| id < -2 || (id >= 0 && id as usize >= obstacles.len()))
        {
            return Err("EAL matrix refers to undefined obstacle".into());
        }
        if geometry_sets.len() != 1 {
            return Err("EAL requires exactly one geometry set (same limitation as EalMan)".into());
        }
        let mut map = Self {
            raw: std::sync::Arc::from(data),
            version,
            default: EalPreset {
                name: "Default".into(),
                eax_words: default_words.remove(0),
            },
            environments,
            geometry_sets,
            mapped_ids,
            nodes,
            zones,
            start,
            matrix,
            obstacles,
            default_obstacle,
            diffraction_boxes,
            apertures: Vec::new(),
        };
        // Match EalMan's ApertureNa/b convention, pairing by preset and instance order.
        for i in 0..64 {
            let mut ends = [std::collections::BTreeMap::<i32, Vec<[f32; 3]>>::new(), std::collections::BTreeMap::new()];
            let names = [format!("Aperture{i}a"), format!("Aperture{i}b")];
            let ids = names.each_ref().map(|name| source_names.iter().position(|s| s.eq_ignore_ascii_case(name)));
            let [Some(a), Some(b)] = ids else { continue };
            for &(id, p) in &instances {
                let side = if id == a { 0 } else if id == b { 1 } else { continue };
                if let Some(env) = map.environment_at_jka(p) { ends[side].entry(env.id).or_default().push(p); }
            }
            for (&preset, aa) in &ends[0] {
                if let Some(bb) = ends[1].get(&preset) {
                    map.apertures.extend(aa.iter().zip(bb).map(|(&a, &b)| EalAperture { preset, a, b }));
                }
            }
        }
        Ok(map)
    }

    pub fn raw_data(&self) -> &[u8] { &self.raw }

    /// Game-facing query. EAGLE stores X/right, Y/up, Z/depth; JKA is Z-up.
    /// Keep the raw query separate for native EalMan/oracle comparisons.
    pub fn environment_at_jka(&self, point: [f32; 3]) -> Option<EnvironmentAt<'_>> {
        self.environment_at([point[0], point[2], point[1]])
    }

    pub fn source_acoustics_jka(
        &self,
        listener: [f32; 3],
        source: [f32; 3],
    ) -> Option<EalSourceAcoustics> {
        self.source_acoustics(
            [listener[0], listener[2], listener[1]],
            [source[0], source[2], source[1]],
        )
    }

    /// Raw EAGLE-space query, matching EalMan's public coordinate convention.
    pub fn environment_at(&self, point: [f32; 3]) -> Option<EnvironmentAt<'_>> {
        if point
            .iter()
            .any(|c| !c.is_finite() || !(-32768.0..=32768.0).contains(c))
        {
            return None;
        }
        let mut child = self.start;
        // EalMan's front/back convention, including its fixed -1.0 tolerance.
        // Guard against malicious loops even after child-index validation.
        for _ in 0..=self.nodes.len() {
            if child & 0x8000_0000 != 0 {
                let zone_index = (child & 0x7fff_ffff) as usize;
                let zone = self.zones.get(zone_index)?;
                let id = if zone.environment_index < 0 {
                    -1
                } else {
                    *self.mapped_ids.get(zone.environment_index as usize)?
                };
                let preset = if id < 0 {
                    &self.default
                } else {
                    self.environments.get(id as usize)?
                };
                return Some(EnvironmentAt {
                    id,
                    zone_index,
                    environment: zone.environment_index,
                    preset,
                });
            }
            let node = self.nodes.get(child as usize)?;
            let signed_distance = (point[0] - node.base[0]) * node.normal[0]
                + (point[1] - node.base[1]) * node.normal[1]
                + (point[2] - node.base[2]) * node.normal[2];
            child = if signed_distance >= -1.0 {
                node.front
            } else {
                node.back
            };
        }
        None
    }
    /// EalMan GetSourceDynamicAttributes: room-to-room obstacle lookup.
    /// No diffraction is applied here; this is equivalent to
    /// EMFLAG_NODIFFRACTION. The native scene uses EalMan with diffraction
    /// enabled; this reader query is retained for validation and diagnostics.
    pub fn source_acoustics(
        &self,
        listener: [f32; 3],
        source: [f32; 3],
    ) -> Option<EalSourceAcoustics> {
        let a = self.environment_at(listener)?;
        let b = self.environment_at(source)?;
        self.obstruction_between(a.environment, b.environment)
    }

    fn obstruction_between(&self, listener_zone: i32, source_zone: i32) -> Option<EalSourceAcoustics> {
        let n = self.mapped_ids.len() + 1;
        let idx = (listener_zone.max(-1) + 1) as usize * n + (source_zone.max(-1) + 1) as usize;
        let obstacle_index = *self.matrix.get(idx)?;
        let obstruction = match obstacle_index {
            -2 => EalObstruction::default(),
            -1 => self.default_obstacle,
            x if x >= 0 => *self.obstacles.get(x as usize)?,
            _ => return None,
        };
        Some(EalSourceAcoustics {
            obstruction,
            index: obstacle_index,
        })
    }

    /// How many zones (environment indices) the obstacle table covers.
    pub fn zone_count(&self) -> usize { self.mapped_ids.len() }

    /// The reverb preset id of zone `zone` (-1: the default).
    pub fn zone_preset(&self, zone: i32) -> i32 {
        usize::try_from(zone).ok().and_then(|z| self.mapped_ids.get(z).copied()).unwrap_or(-1)
    }

    /// EalMan's obstacle table: what a sound in `source` zone gets heard
    /// from `listener` zone (-1 the default zone), and the table entry
    /// (-2 nothing, -1 the default obstacle, else the obstacle index).
    pub fn obstacle_between(&self, listener: i32, source: i32) -> Option<(i32, EalObstruction)> {
        let n = self.mapped_ids.len() + 1;
        let index = *self.matrix.get((listener.max(-1) + 1) as usize * n + (source.max(-1) + 1) as usize)?;
        let obstruction = match index {
            -2 => EalObstruction::default(),
            -1 => self.default_obstacle,
            x => *self.obstacles.get(usize::try_from(x).ok()?)?,
        };
        Some((index, obstruction))
    }

    /// Every leaf of the tree as the shape it covers, in JKA coordinates.
    /// Faces on EalMan's +-32768 range bounds are left out.
    pub fn cells_jka(&self) -> Vec<EalCell> {
        const RANGE: f64 = 32768.0;
        let jka = |p: [f64; 3]| [p[0] as f32, p[2] as f32, p[1] as f32];
        let bounds: Vec<([f64; 3], f64)> = (0..3)
            .flat_map(|axis| {
                let n = |s: f64| std::array::from_fn::<f64, 3, _>(|c| if c == axis { s } else { 0.0 });
                [(n(1.0), -RANGE), (n(-1.0), -RANGE)]
            })
            .collect();
        let mut cells = Vec::new();
        let mut pending = vec![(self.start, bounds.clone())];
        while let Some((child, planes)) = pending.pop() {
            if child & 0x8000_0000 != 0 {
                let cell = (child & 0x7fff_ffff) as usize;
                let Some(zone) = self.zones.get(cell) else { continue };
                let faces = (bounds.len()..planes.len())
                    .filter_map(|i| {
                        let polygon = cell_face(&planes, i);
                        (!polygon.is_empty()).then(|| EalFace {
                            points: polygon.into_iter().map(jka).collect(),
                            outward: jka(planes[i].0.map(|c| -c)),
                        })
                    })
                    .collect();
                let preset = if zone.environment_index < 0 { -1 } else { self.zone_preset(zone.environment_index) };
                cells.push(EalCell { cell, zone: zone.environment_index, preset, faces });
                continue;
            }
            let Some(node) = self.nodes.get(child as usize) else { continue };
            let n = node.normal.map(f64::from);
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length < 1e-9 { continue; }
            let n = n.map(|c| c / length);
            let base = node.base.map(f64::from);
            // Front: (p - base) . normal >= -1 (in the file's units of the
            // unnormalized normal, as EalMan tests it).
            let d = (n[0] * base[0] + n[1] * base[1] + n[2] * base[2]) - 1.0 / length;
            let mut front = planes.clone();
            front.push((n, d));
            let mut back = planes;
            back.push((n.map(|c| -c), -d));
            pending.push((node.back, back));
            pending.push((node.front, front));
        }
        cells.sort_by_key(|cell| cell.cell);
        cells
    }

    pub fn preset_by_id(&self, id: i32) -> Option<&EalPreset> {
        if id == -1 {
            Some(&self.default)
        } else {
            self.environments.get(usize::try_from(id).ok()?)
        }
    }
}

// EchoField can borrow the existing authored baseline without parsing .eal twice.
// This is a read-only adapter, not a replacement for EalMan's diffraction or
// an active hybrid routing path. The native EAL scene remains unchanged.
impl jka_echofield::AuthoredAcoustics for EalMap {
    fn baseline(&self, listener: [f32; 3], source: [f32; 3]) -> Option<jka_echofield::AuthoredBaseline<'_>> {
        let a = self.environment_at_jka(listener)?;
        let b = self.environment_at_jka(source)?;
        let obstacle = self.source_acoustics_jka(listener, source).map(|s| jka_echofield::AuthoredObstacle {
            index: s.index,
            level_mb: s.obstruction.level_mb,
            lf_ratio: s.obstruction.lf_ratio,
            room_ratio: s.obstruction.room_ratio,
            obstructs: s.obstruction.obstructs,
        });
        Some(jka_echofield::AuthoredBaseline {
            listener_environment_id: a.id,
            source_environment_id: b.id,
            listener_preset_words: &a.preset.eax_words,
            source_preset_words: &b.preset.eax_words,
            obstacle,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chunk(tag: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::from(*tag);
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
        if bytes.len() & 1 != 0 {
            out.push(0);
        }
        out
    }
    fn fixture() -> Vec<u8> {
        let mut envp = b"envp".to_vec();
        envp.extend(chunk(b"num ", &1u32.to_le_bytes()));
        let mut n = [0u8; 32];
        n[..4].copy_from_slice(b"Cave");
        envp.extend(chunk(b"nams", &n));
        envp.extend(chunk(b"lisp", &[0u8; 112]));
        let mut gema = Vec::new();
        for value in [0u32, 1, 0, 1, 2] {
            gema.extend_from_slice(&value.to_le_bytes());
        }
        gema.extend_from_slice(&0i32.to_le_bytes()); // environmental preset ID
        gema.extend_from_slice(&(-1i32).to_le_bytes()); // diffraction index
        for _ in 0..4 {
            gema.extend_from_slice(&(-2i32).to_le_bytes());
        } // obstacles matrix
          // Plane x=0, normal=(1,0,0), leaves 0 and 1.
        for f in [0f32, 0., 0., 1., 0., 0.] {
            gema.extend_from_slice(&f.to_le_bytes());
        }
        gema.extend_from_slice(&0x8000_0000u32.to_le_bytes());
        gema.extend_from_slice(&0x8000_0001u32.to_le_bytes());
        for _ in 0..3 {
            gema.extend_from_slice(&0u32.to_le_bytes());
        }
        for i in [0i32, 0i32, 0i32, -1i32] {
            gema.extend_from_slice(&i.to_le_bytes());
        }
        gema.extend_from_slice(&0u32.to_le_bytes());
        let mut gemp = b"gemp".to_vec();
        gemp.extend(chunk(b"num ", &1u32.to_le_bytes()));
        let mut geom_name = [0u8; 32];
        geom_name[..4].copy_from_slice(b"Main");
        gemp.extend(chunk(b"nams", &geom_name));
        gemp.extend(chunk(b"gema", &gema));
        let mut riff = b"eal ".to_vec();
        riff.extend(chunk(b"majv", &3u32.to_le_bytes()));
        riff.extend(chunk(b"minv", &0u32.to_le_bytes()));
        riff.extend(chunk(b"denv", &[0u8; 112]));
        riff.extend(chunk(b"LIST", &envp));
        riff.extend(chunk(b"LIST", &gemp));
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&(riff.len() as u32).to_le_bytes());
        file.extend(riff);
        file
    }
    #[test]
    fn zones_follow_eaxman_one_unit_plane_tolerance() {
        let map = EalMap::decode(&fixture()).unwrap();
        assert_eq!(map.version, (3, 0));
        assert_eq!(
            map.environment_at([2., 0., 0.]).unwrap().preset.name,
            "Cave"
        );
        assert_eq!(map.environment_at([-0.5, 0., 0.]).unwrap().id, 0);
        assert_eq!(map.environment_at([-2., 0., 0.]).unwrap().id, -1);
    }
    #[test]
    fn jka_queries_use_height_for_eagle_y_on_both_sides_of_the_obstacle_matrix() {
        let mut map = EalMap::decode(&fixture()).unwrap();
        // A horizontal acoustic partition: game height, not game depth,
        // determines the room. The matrix is deliberately asymmetric.
        map.nodes[0].normal = [0.0, 1.0, 0.0];
        map.matrix = vec![-2, -1, -2, -2];
        let upstairs = [0.0, -20.0, 20.0];
        let downstairs = [0.0, 20.0, -20.0];
        assert_eq!(map.environment_at_jka(upstairs).unwrap().id, 0);
        assert_eq!(map.environment_at_jka(downstairs).unwrap().id, -1);
        assert_eq!(map.source_acoustics_jka(downstairs, upstairs).unwrap().index, -1);
        assert_eq!(map.source_acoustics_jka(upstairs, downstairs).unwrap().index, -2);
    }
    #[test]
    fn invalid_child_reference_is_rejected() {
        let mut file = fixture();
        // Locate the chunk, then the known fixture's arrays and first node.
        // Searching for an unaligned integer also matches unrelated float bytes.
        let gema = file
            .windows(4)
            .position(|window| window == b"gema")
            .unwrap()
            + 8;
        let offset = gema + 20 + 4 + 4 + 16 + 24;
        file[offset..offset + 4].copy_from_slice(&0x8000_0099u32.to_le_bytes());
        assert!(EalMap::decode(&file).is_err());
    }
    #[test]
    fn cyclic_tree_is_rejected_at_load_time() {
        let mut file = fixture();
        let gema = file
            .windows(4)
            .position(|window| window == b"gema")
            .unwrap()
            + 8;
        let offset = gema + 20 + 4 + 4 + 16 + 24;
        file[offset..offset + 4].copy_from_slice(&0u32.to_le_bytes());
        assert!(EalMap::decode(&file).unwrap_err().contains("cyclic"));
    }
    #[test]
    fn historical_understated_geometry_lengths_are_recovered_within_buffer() {
        let mut file = fixture();
        let gema = file
            .windows(4)
            .position(|window| window == b"gema")
            .unwrap();
        let gemp = file
            .windows(4)
            .position(|window| window == b"gemp")
            .unwrap();
        for offset in [4, gema + 4, gemp - 4] {
            let size = number(&file, offset).unwrap();
            file[offset..offset + 4].copy_from_slice(&(size - 4).to_le_bytes());
        }
        assert!(EalMap::decode(&file).is_ok());
        file.truncate(gema + 16);
        assert!(EalMap::decode(&file).is_err());
    }
    #[test]
    fn correctly_uses_eal_riff_fourcc_and_rejects_old_typo() {
        let ok = fixture();
        assert!(EalMap::decode(&ok).is_ok());
        let mut broken = ok;
        broken[8..12].copy_from_slice(b"eam ");
        assert!(EalMap::decode(&broken).is_err());
    }
    #[test]
    fn default_obstruction_matrix_does_not_invent_occlusion() {
        let map = EalMap::decode(&fixture()).unwrap();
        let attrs = map
            .source_acoustics([2.0, 0.0, 0.0], [-2.0, 0.0, 0.0])
            .unwrap();
        assert_eq!(attrs.index, -2);
        assert_eq!(attrs.obstruction.level_mb, 0);
        assert!(!attrs.obstruction.obstructs);
    }
    #[test]
    fn truncation_is_rejected() {
        let mut file = fixture();
        file.pop();
        assert!(EalMap::decode(&file).is_err());
    }
}
