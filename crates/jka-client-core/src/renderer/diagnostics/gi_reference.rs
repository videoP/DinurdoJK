//! Scene export for the offline GI reference tracer (tools/gi_reference).
//! Off unless DJK_GI_REFERENCE names an existing folder. Little-endian words:
//! geometry, materials and lamps exactly as the GI code receives them.
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER.get_or_init(|| std::env::var_os("DJK_GI_REFERENCE").map(PathBuf::from).filter(|p| p.is_dir())).as_ref()
}

fn write(name: &str, parts: &[&[u8]]) {
    let Some(folder) = folder() else { return };
    let result = std::fs::File::create(folder.join(name)).and_then(|file| {
        let mut file = std::io::BufWriter::new(file);
        for part in parts { file.write_all(part)?; }
        file.flush()
    });
    match result {
        Ok(()) => eprintln!("[GI REFERENCE] wrote {name}"),
        Err(error) => eprintln!("[GI REFERENCE] {name}: {error}"),
    }
}

/// `words`: the packed StaticScene table (static_scene.rs header). `pages`: the
/// lightmap page of each of its triangles.
pub(in crate::renderer) fn scene(words: &[u32], pages: &[u32], vertices: &[crate::renderer::GpuVertex],
    masks: &[crate::renderer::lighting::ray_tracing::RtAlphaMaskSource]) {
    if folder().is_none() { return; }
    let vertices: Vec<[f32; 8]> = vertices.iter().map(|v| [v.position[0], v.position[1], v.position[2],
        v.normal[0], v.normal[1], v.normal[2], v.uv[0], v.uv[1]]).collect();
    write("scene.bin", &[bytemuck::cast_slice(&[words.len() as u32, pages.len() as u32, vertices.len() as u32]),
        bytemuck::cast_slice(words), bytemuck::cast_slice(pages), bytemuck::cast_slice(&vertices)]);
    let mut out = vec![masks.len() as u32, std::mem::size_of::<crate::renderer::lighting::ray_tracing::RtAlphaVertexGpu>() as u32 / 4];
    for mask in masks {
        let t = &mask.material.texture;
        out.extend([mask.vertices.len() as u32, mask.indices.len() as u32, t.width, t.height,
            u32::from(t.clamp), u32::from(t.color), u32::from(mask.material.glass), t.pixels.len() as u32]);
        out.extend_from_slice(bytemuck::cast_slice(&mask.vertices));
        out.extend_from_slice(&mask.indices);
        out.extend_from_slice(&t.pixels);
    }
    write("masks.bin", &[bytemuck::cast_slice(&out)]);
}

/// Each lamp: position+radius, normal+sidedness, multiplier+spread, quad half
/// axis x + half length y (0 without a rectangle). First record: direction and
/// irradiance / pi of the sun or moon.
pub(in crate::renderer) fn lamps(name: &str, lamps: &[crate::renderer::lighting::surfel_gi::live::RcLamp],
    celestial: Option<crate::scene::DirectionalSun>) {
    if folder().is_none() || lamps.is_empty() { return; }
    static LAST: std::sync::Mutex<Option<(String, usize, u32)>> = std::sync::Mutex::new(None);
    let mut out: Vec<[f32; 16]> = Vec::with_capacity(lamps.len() + 1);
    out.push(celestial.map_or([0.0; 16], |sun| {
        let d = -glam::Vec3::from_array(sun.direction).normalize_or_zero();
        let c = sun.color.map(|c| c * sun.intensity.max(0.0) / 255.0);
        [d.x, d.y, d.z, 0.0, c[0], c[1], c[2], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }));
    out.extend(lamps.iter().map(|l| {
        let q = l.bake_quad.map_or([0.0; 4], |q| [q.axis_x[0], q.axis_x[1], q.axis_x[2], q.half_y]);
        [l.position[0], l.position[1], l.position[2], l.radius, l.emitter[0], l.emitter[1], l.emitter[2], l.emitter[3],
            l.bake_rgb[0], l.bake_rgb[1], l.bake_rgb[2], l.bake_spread, q[0], q[1], q[2], q[3]]
    }));
    // Rewrite only on a changed list: this is called every frame.
    let bytes: &[u8] = bytemuck::cast_slice(&out);
    let key = (name.to_owned(), out.len(), bytes.iter().fold(0u32, |h, &b| h.wrapping_mul(16_777_619) ^ u32::from(b)));
    if let Ok(mut last) = LAST.lock() {
        if last.as_ref() == Some(&key) { return; }
        write(name, &[bytes]);
        *last = Some(key);
    }
}
