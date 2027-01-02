"""Serve the Three.js HMM lab on localhost and rebuild its native mesher on demand."""

import argparse
import http.server
import json
import math
import os
from pathlib import Path
import random
import struct
import subprocess
import threading
import urllib.parse
import webbrowser
import zipfile
import zlib


LAB = Path(__file__).resolve().parent
ROOT = LAB.parents[1]
CLIENT = ROOT / "crates/jka-client-core/src"
MODULES = {
    name: CLIENT / f"scene/hmm/{name}.rs" for name in ("algorithm", "source", "project", "simplify", "normal")
}
MODULES["generated_height"] = CLIENT / "materials/generated_height.rs"
MODULES["vision_normal"] = CLIENT / "materials/vision_normal.rs"
MODULES["maps"] = LAB / "maps.rs"
LIBRARIES = ("spade", "glam", "meshopt", "bytemuck", "image", "rayon")
STATIC = LAB / "static version"
SAMPLES = {
    "/sample/ribs": ("assets1.pk3", "textures/quicktrip/qt_wall_insets.jpg"),
    "/sample/crate": ("assets8_pbr1.pk3", "textures/desert/crate2_lid_nh.tga"),
}
SETTINGS = {
    "algorithm": "0", "channel": "red", "tolerance": "0.16", "budget": "8192",
    "size": "512", "repeats": "1", "radius": "0", "sigma": "24", "format": "auto",
}
UPLOAD_LIMIT = 32 * 1024 * 1024
NO_WINDOW = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0


def corpus(folders):
    """Index just the companions of the manifest. Never extract an archive."""
    materials = json.loads((STATIC / "JKA_HMM_Corpus/hmm-corpus.json").read_text())["materials"]
    entries = {}
    wanted = {}
    for index, material in enumerate(materials):
        shader = material["key"].split("/", 1)[1]
        diffuse = STATIC / material["inputs"]["diffuse"]
        for key in ("key", "selected", "normalConfirmed", "inputs"):
            material.pop(key, None)
        material.update(shader=shader, diffuse=f"/input/{index}/{diffuse.name}")
        entries[material["diffuse"]] = (diffuse, None)
        for kind in ("nh", "n"):
            for ext in ("tga", "png", "jpg"):
                wanted[f"{shader}_{kind}.{ext}".lower()] = (index, kind)
    for folder in folders:
        for pack in sorted(folder.glob("*pbr*.pk3"), reverse=True):
            try:
                with zipfile.ZipFile(pack) as archive:
                    for item in archive.infolist():
                        match = wanted.get(item.filename.lower())
                        if match and item.file_size <= UPLOAD_LIMIT:
                            index, kind = match
                            if kind not in materials[index]:
                                route = f"/input/{index}/{Path(item.filename).name}"
                                entries[route] = (pack, item.filename)
                                materials[index][kind] = route
            except (OSError, zipfile.BadZipFile) as error:
                print(f"Skipping {pack}: {error}")
    return materials, entries


class Mesher:
    def __init__(self):
        self.lock = threading.Lock()
        self.profile = ROOT / "target/fast"
        suffix = ".exe" if os.name == "nt" else ""
        self.executable = self.profile / f"hmm-lab{suffix}"

    def dependencies(self):
        # Match the Cargo fingerprints of one game build. The profile can
        # contain old non-LTO rlibs with the same crate name.
        fingerprints = self.profile / ".fingerprint"
        builds = sorted(fingerprints.glob("jka-client-core-*/lib-jka_client_core.json"),
                        key=lambda path: path.stat().st_mtime_ns, reverse=True)
        for build in builds:
            dependencies = {name: digest.to_bytes(8, "little").hex()
                            for _, name, _, digest in json.loads(build.read_text())["deps"]}
            if not all(name in dependencies for name in LIBRARIES):
                continue
            libraries = {}
            for name in LIBRARIES:
                for marker in fingerprints.glob(f"{name}-*/lib-{name}"):
                    rlib = self.profile / "deps" / f"lib{marker.parent.name}.rlib"
                    if rlib.is_file() and marker.read_text().strip() == dependencies[name]:
                        libraries[name] = rlib
                        break
            if len(libraries) == len(LIBRARIES):
                return libraries
        raise RuntimeError(r"No compatible game dependencies. Run .\build.ps1 -Fast -Output C:\Games\JK first.")

    def prepare(self):
        with self.lock:
            deps = self.profile / "deps"
            libraries = self.dependencies()

            adapter = LAB / "mesher.rs"
            watch = [Path(__file__), adapter, *MODULES.values(), *libraries.values()]
            watch.extend((CLIENT / "scene/hmm/source").glob("*.rs"))
            if self.executable.exists() and self.executable.stat().st_mtime_ns >= max(p.stat().st_mtime_ns for p in watch):
                return self.executable

            declarations = "\n".join(f'#[path = "{path.as_posix()}"] mod {name};' for name, path in MODULES.items())
            source = adapter.read_text(encoding="utf-8").replace("// SHARED_MODULES", declarations)
            command = ["rustc", "-", "--crate-name", "hmm_lab", "--edition=2024", "-Adead_code",
                       "-Copt-level=2", "-Cpanic=abort", "-Cdebuginfo=0",
                       "-L", f"dependency={deps}", "-o", str(self.executable)]
            for name, path in libraries.items():
                command.extend(("--extern", f"{name}={path}"))
            print("Building the HMM lab mesher from the renderer sources…", flush=True)
            build = subprocess.run(command, input=source.encode(), capture_output=True, cwd=ROOT, creationflags=NO_WINDOW)
            if build.returncode:
                raise RuntimeError(build.stderr.decode(errors="replace").strip())
            return self.executable


def demo_image():
    """A deterministic noisy ridge pattern, encoded as a grayscale PNG."""
    rng = random.Random(133)
    size = 256
    rows = bytearray()
    for y in range(size):
        rows.append(0)  # PNG filter type
        for x in range(size):
            phase = x / 32 % 1
            rib = max(0, min(1, (phase - 0.17) / 0.10, (0.67 - phase) / 0.14))
            wear = 6 * math.cos(y / size * 4 * math.pi) + rng.gauss(0, 4)
            rows.append(round(max(0, min(255, 66 + 94 * rib + wear))))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", size, size, 8, 0, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


class LabHandler(http.server.BaseHTTPRequestHandler):
    def send_data(self, data, content_type):
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        try:
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        if path in ("/", "/index.html"):
            html = (STATIC / "index.html").read_bytes()
            self.send_data(html.replace(b'<html ', b'<html data-native="1" ', 1), "text/html; charset=utf-8")
        elif path == "/lab.css":
            self.send_data((STATIC / "lab.css").read_bytes(), "text/css")
        elif path in ("/lab.js", "/compare.js", "/preview.js", "/browser.js", "/shape-metrics.js", "/maps.js", "/catalog.js"):
            self.send_data((STATIC / path[1:]).read_bytes(), "text/javascript; charset=utf-8")
        elif path == "/corpus":
            self.send_data(json.dumps(self.server.materials).encode(), "application/json")
        elif path in self.server.entries:
            file, name = self.server.entries[path]
            try:
                if name:
                    with zipfile.ZipFile(file) as archive:
                        data = archive.read(name)
                else:
                    data = file.read_bytes()
                self.send_data(data, "application/octet-stream")
            except (OSError, KeyError, zipfile.BadZipFile):
                self.send_error(404, "Input unavailable. Check the corpus and restart the lab.")
        elif path in ("/experiments", "/experiments/"):
            self.send_response(302)
            self.send_header("Location", "/?benchmark")
            self.end_headers()
        elif path == "/benchmark-results.json":
            self.send_data((STATIC / path[1:]).read_bytes(), "application/json")
        elif path.startswith("/JKA_HMM_Corpus/"):
            file = (STATIC / path[1:]).resolve()
            if file.is_relative_to(STATIC / "JKA_HMM_Corpus") and file.is_file():
                self.send_data(file.read_bytes(), "application/octet-stream")
            else:
                self.send_error(404)
        elif path == "/standalone.html":
            self.send_data((LAB / "standalone.html").read_bytes(), "text/html; charset=utf-8")
        elif path == "/viewer.js":
            self.send_data((LAB / path[1:]).read_bytes(), "text/javascript; charset=utf-8")
        elif path in ("/vendor/three.module.min.js", "/vendor/OrbitControls.js"):
            self.send_data((LAB / path.lstrip("/")).read_bytes(), "text/javascript; charset=utf-8")
        elif path == "/sample/demo":
            self.send_data(self.server.demo, "image/png")
        elif path in SAMPLES:
            package, entry = SAMPLES[path]
            for folder in self.server.assets:
                try:
                    with zipfile.ZipFile(folder / package) as archive:
                        self.send_data(archive.read(entry), "application/octet-stream")
                        return
                except (FileNotFoundError, KeyError, zipfile.BadZipFile):
                    continue
            self.send_error(404, "Sample unavailable. Start with --assets pointing to your JKA base folder.")
        elif path == "/favicon.ico":
            self.send_response(204)
            self.end_headers()
        else:
            self.send_error(404)

    def do_POST(self):
        url = urllib.parse.urlsplit(self.path)
        if url.path not in ("/map", "/field", "/mesh"):
            self.send_error(404)
            return
        origin = self.headers.get("Origin")
        if origin and origin != f"http://127.0.0.1:{self.server.server_port}":
            self.send_error(403)
            return
        params = urllib.parse.parse_qs(url.query)
        try:
            length = int(self.headers.get("Content-Length", "0"))
            limit = 4096 * 4096 * 4 + 12 if url.path == "/field" else UPLOAD_LIMIT
            if not 0 < length <= limit:
                self.send_error(413, "Choose an image under 32 MiB.")
                return
            image = self.rfile.read(length)
            executable = self.server.mesher.prepare()
            if url.path == "/map":
                args = ["map", params["method"][0], params.get("format", ["auto"])[0], params.get("shader", [""])[0]]
            elif url.path == "/field":
                args = ["field", params["channel"][0], params["size"][0]]
            else:
                args = [params.get(key, [default])[0] for key, default in SETTINGS.items()]
            result = subprocess.run([str(executable), *args], input=image, capture_output=True,
                                    timeout=45, creationflags=NO_WINDOW)
            if result.returncode:
                message = result.stderr.decode(errors="replace").strip() or "Mesher exited unexpectedly."
                self.send_error(422, "Could not process input", message)
            else:
                self.send_data(result.stdout, "application/octet-stream")
        except subprocess.TimeoutExpired:
            self.send_error(504, "Meshing timed out. Try a smaller heightmap, filter radius, or triangle budget.")
        except (KeyError, ValueError, OSError, RuntimeError) as error:
            print(error, flush=True)
            self.send_error(500, "Could not run the mesher. See the server terminal for details.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, action="append", default=[], help="JKA base directory for the game presets")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()
    mesher = Mesher()
    try:
        mesher.prepare()
    except (OSError, RuntimeError) as error:
        parser.exit(1, f"{error}\n")

    with http.server.ThreadingHTTPServer(("127.0.0.1", args.port), LabHandler) as server:
        server.mesher = mesher
        server.assets = [*args.assets, ROOT / "base", Path("C:/Games/JK Assets/JKA/base")]
        server.materials, server.entries = corpus(server.assets)
        server.demo = demo_image()
        url = f"http://127.0.0.1:{server.server_port}/"
        print(f"HMM Lab · {url}", flush=True)
        if not args.no_browser:
            webbrowser.open(url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
