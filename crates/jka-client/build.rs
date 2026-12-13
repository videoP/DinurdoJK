mod settings_search_codegen;
mod shader_source_codegen;
use std::{
    env, fs,
    io::{BufReader, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const ICON_SIZE: usize = 256;

fn main() {
    // Keep the embedded timestamp tied to the sources that produced this
    // executable. If nothing changed, Cargo does not relink the binary, so the
    // previous compile time remains the correct one.
    println!("cargo:rerun-if-changed=src");

    println!("cargo:rerun-if-changed=shader_source_codegen.rs");
    println!("cargo:rerun-if-changed=bsp_surface_codegen.rs");
    shader_source_codegen::generate(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_shaders"),
    ).expect("expand shared WGSL source modules");
    shader_source_codegen::generate_slang(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_slang"),
    ).expect("expand shared Slang source modules");
    build_slang_bsp_fragment();
    // Optional local-only NWH module. Its absence must not break public builds.
    let nwh_private = Path::new("src/net/nwh_private.rs");
    println!("cargo:rerun-if-changed={}", nwh_private.display());
    println!("cargo:rustc-check-cfg=cfg(djk_nwh_private)");
    if nwh_private.is_file() {
        println!("cargo:rustc-cfg=djk_nwh_private");
    }
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=../../icon.png");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-env-changed=DINURDOJK_UPDATE_PUBLIC_KEY_HEX");
    emit_build_timestamp();
    settings_search_codegen::generate(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("settings_search_index.rs"),
    ).expect("generate Settings search index");

    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }

    // Windows defaults to Common Controls v5 unless the executable manifest
    // requests v6. TaskDialogIndirect is ordinal 345 and exists only in v6;
    // unoptimized builds can retain code that imports this function.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let app_manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("DinurdoJK.manifest");
        println!("cargo:rerun-if-changed={}", app_manifest.display());
        // The winit thread runs every synchronous event handler (map-prepared,
        // session build, VFS fingerprint). The 1 MiB default overflowed twice
        // (2026-11-02, 2026-12-09); reserve 16 MiB. Pages commit on demand.
        println!("cargo:rustc-link-arg-bin=DinurdoJK=/STACK:16777216");
        println!("cargo:rustc-link-arg-bin=DinurdoJK=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=DinurdoJK=/MANIFESTINPUT:{}",
            app_manifest.display()
        );
    }

    if let Err(error) = build_windows_icon() {
        panic!("failed to embed ../../icon.png as the DinurdoJK executable icon: {error}");
    }

    // Import by name is delay-loaded: startup preloads phonon.dll from an
    // absolute dependencies path before audionimbus is first called.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=DinurdoJK=/DELAYLOAD:phonon.dll");
        println!("cargo:rustc-link-lib=delayimp");
    }

    if let Err(error) = copy_steam_audio_runtime_dll() {
        println!("cargo:warning=could not stage phonon.dll in DinurdoJK/dependencies: {error}");
    }
}

fn build_slang_bsp_fragment() {
    const SOURCE: &str = "src/shader_modules/materials/bsp_minimal.slang";
    println!("cargo:rerun-if-changed={SOURCE}");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    // Normal builds never execute Slang. Refresh the reviewed SPIR-V artifacts
    // explicitly with tools/slang_integration/compile_minimal_spirv.ps1.
    let artifacts: Vec<_> = (0..3).map(|recipe| format!(
        "include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/shader_modules/materials/slang-bsp-minimal-{recipe}.spv\")) as &[u8]"
    )).collect();
    let table = format!("const MODULES: Option<[&[u8]; 3]> = Some([{}]);", artifacts.join(", "));
    // DXIL is not automatically trusted just because slangc compiled it.
    // Only fixed first-party source-tree paths are embedded; the runtime
    // requires a reviewed SHA-256 allowlist entry before passthrough.
    // Watch the directory so adding an optional artifact triggers a rebuild
    // without marking each missing artifact as a stale build input.
    println!("cargo:rerun-if-changed=src/shader_modules/materials");
    let mut dxil = Vec::new();
    for recipe in 0..3 {
        let filename = format!("src/shader_modules/materials/slang-bsp-minimal-{recipe}.dxil");
        if Path::new(&filename).is_file() {
            dxil.push(format!("Some(include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{filename}\")) as &[u8])"));
        } else {
            dxil.push("None".to_owned());
        }
    }
    let table = format!("{table}\nconst DXIL_MODULES: [Option<&[u8]>; 3] = [{}];", dxil.join(", "));
    fs::write(out.join("slang_bsp_minimal.rs"), table).expect("write Slang BSP fragment table");
}

fn emit_build_timestamp() {
    // Respect SOURCE_DATE_EPOCH when a reproducible-build environment supplies
    // it; otherwise capture when this crate is actually rebuilt.
    let epoch_seconds = env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is before the Unix epoch")
                .as_secs() as i64
        });
    let timestamp = format_utc_timestamp(epoch_seconds);
    println!("cargo:rustc-env=DINURDOJK_BUILD_UTC={timestamp}");
}

fn format_utc_timestamp(epoch_seconds: i64) -> String {
    let days = epoch_seconds.div_euclid(86_400);
    let seconds_of_day = epoch_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

// Gregorian civil date from days since 1970-01-01. Kept here so build info
// does not need another dependency just to format one timestamp.
fn civil_from_days(days_since_unix_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096)
            / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year =
        day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

/// audionimbus-sys auto-installs Steam Audio's `phonon.dll` into its own
/// build-script OUT_DIR, but Cargo never copies a dependency's runtime DLL
/// into the game's dependencies directory. The MSVC import is delay-loaded;
/// runtime startup preloads the exact DLL path before the first Steam Audio call.
fn copy_steam_audio_runtime_dll() -> Result<(), Box<dyn std::error::Error>> {
    // OUT_DIR is target/<profile>/build/DinurdoJK-<hash>/out (classic Cargo
    // layout) or target/<profile>/build/DinurdoJK/<hash>/out (newer Cargo
    // build-dir layout). The profile directory, where the .exe lands, is the
    // parent of that `build` directory in both.
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?);
    let build_dir = out_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .ok_or("OUT_DIR has no build directory ancestor")?;
    let profile_dir = build_dir
        .parent()
        .ok_or("build directory has no profile directory ancestor")?;

    // audionimbus-sys-<hash>/out (classic) or audionimbus-sys/<hash>/out (new).
    let mut script_dirs = Vec::new();
    for entry in fs::read_dir(build_dir)?.filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("audionimbus-sys-") {
            script_dirs.push(entry.path());
        } else if name == "audionimbus-sys" {
            script_dirs.extend(fs::read_dir(entry.path())?.filter_map(Result::ok).map(|e| e.path()));
        }
    }
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in script_dirs {
        let candidate = dir.join("out").join("lib").join("phonon.dll");
        if !candidate.is_file() {
            continue;
        }
        let modified = fs::metadata(&candidate)?.modified()?;
        if newest.as_ref().is_none_or(|(seen, _)| modified > *seen) {
            newest = Some((modified, candidate));
        }
    }

    let Some((_, source)) = newest else {
        // Not an error: audionimbus-sys may not have run yet on a fresh
        // `cargo check`, or Steam Audio was supplied another way.
        return Ok(());
    };
    let dependencies = profile_dir.join("DinurdoJK").join("dependencies");
    fs::create_dir_all(&dependencies)?;
    let destination = dependencies.join("phonon.dll");
    fs::copy(&source, &destination)?;
    println!("cargo:rerun-if-changed={}", source.display());
    Ok(())
}

fn build_windows_icon() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("missing manifest directory")?);
    let icon_png = manifest_dir.join("..\\..\\icon.png");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?);
    let icon_ico = out_dir.join("DinurdoJK.ico");
    let resource_script = out_dir.join("DinurdoJK.rc");
    let resource_file = out_dir.join("DinurdoJK.res");

    write_ico(&icon_png, &icon_ico)?;
    let icon_ico_for_rc = icon_ico.to_string_lossy().replace('\\', "/");
    fs::write(
        &resource_script,
        format!("1 ICON \"{icon_ico_for_rc}\"\r\n"),
    )?;

    let rc = find_resource_compiler()?;
    let status = Command::new(rc)
        .args([
            "/nologo",
            &format!("/fo{}", resource_file.display()),
            resource_script
                .to_str()
                .ok_or("invalid resource script path")?,
        ])
        .status()?;
    if !status.success() {
        return Err(format!("rc.exe exited with {status}").into());
    }

    println!(
        "cargo:rustc-link-arg-bin=DinurdoJK={}",
        resource_file.display()
    );
    Ok(())
}

fn find_resource_compiler() -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Ok(path) = which::which("rc.exe") {
        return Ok(path);
    }

    let program_files = env::var_os("ProgramFiles(x86)")
        .or_else(|| env::var_os("ProgramFiles"))
        .ok_or("Program Files directory is unavailable")?;
    let sdk_bin = PathBuf::from(program_files).join("Windows Kits\\10\\bin");
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".into());
    let sdk_arch = match target_arch.as_str() {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };

    let mut versions = fs::read_dir(sdk_bin)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    versions.sort();
    versions.reverse();
    for version in versions {
        let candidate = version.join(sdk_arch).join("rc.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("could not locate Windows SDK rc.exe".into())
}

fn write_ico(png_path: &Path, ico_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let file = fs::File::open(png_path)?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info()?;
    let mut source = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("PNG has no output buffer")?
    ];
    let frame = reader.next_frame(&mut source)?;
    let source = &source[..frame.buffer_size()];
    let width = frame.width as usize;
    let height = frame.height as usize;
    let mut rgba = vec![[0_u8; 4]; ICON_SIZE * ICON_SIZE];

    for y in 0..ICON_SIZE {
        let source_y = y * height / ICON_SIZE;
        for x in 0..ICON_SIZE {
            let source_x = x * width / ICON_SIZE;
            let source_index = source_y * width + source_x;
            rgba[y * ICON_SIZE + x] = match frame.color_type {
                png::ColorType::Rgba => {
                    let index = source_index * 4;
                    [
                        source[index],
                        source[index + 1],
                        source[index + 2],
                        source[index + 3],
                    ]
                }
                png::ColorType::Rgb => {
                    let index = source_index * 3;
                    [source[index], source[index + 1], source[index + 2], 255]
                }
                png::ColorType::GrayscaleAlpha => {
                    let index = source_index * 2;
                    [
                        source[index],
                        source[index],
                        source[index],
                        source[index + 1],
                    ]
                }
                png::ColorType::Grayscale => {
                    let value = source[source_index];
                    [value, value, value, 255]
                }
                png::ColorType::Indexed => {
                    return Err("indexed PNG icons are not supported".into());
                }
            };
        }
    }

    let mut png_data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_data, ICON_SIZE as u32, ICON_SIZE as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        let rgba_data = rgba
            .iter()
            .flat_map(|pixel| pixel.iter().copied())
            .collect::<Vec<_>>();
        writer.write_image_data(&rgba_data)?;
    }

    let mut output = Vec::with_capacity(6 + 16 + png_data.len());
    output.write_all(&0_u16.to_le_bytes())?;
    output.write_all(&1_u16.to_le_bytes())?;
    output.write_all(&1_u16.to_le_bytes())?;
    output.push(0);
    output.push(0);
    output.push(0);
    output.push(0);
    output.write_all(&1_u16.to_le_bytes())?;
    output.write_all(&32_u16.to_le_bytes())?;
    output.write_all(&(png_data.len() as u32).to_le_bytes())?;
    output.write_all(&22_u32.to_le_bytes())?;
    output.extend_from_slice(&png_data);
    fs::write(ico_path, output)?;
    Ok(())
}

mod which {
    use std::{env, path::PathBuf, process::Command};

    pub fn which(command: &str) -> Result<PathBuf, ()> {
        let path = env::var_os("PATH").ok_or(())?;
        for directory in env::split_paths(&path) {
            let candidate = directory.join(command);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        let output = Command::new("where.exe")
            .arg(command)
            .output()
            .map_err(|_| ())?;
        if !output.status.success() {
            return Err(());
        }
        String::from_utf8(output.stdout)
            .ok()
            .and_then(|line| line.lines().next().map(PathBuf::from))
            .ok_or(())
    }
}
