"""Package the existing local images for file: use. No server needed at runtime."""
import argparse
import base64
import json
from pathlib import Path
import struct
from zipfile import ZipFile

from serve import STATIC, corpus

# Two or three examples per corpus category. Keep the diffuse-only ribs and
# uniform gray as controls alongside genuine normal and normal-height pairs.
STARTERS = """
desert/crate2_lid imperial/wall_vent
quicktrip/qt_wall_insets rail/brasspanel taspir/panelling1
bounty/hexfloor bounty/new_hexfloor rooftop/office_floor1
korriban/k_wall6 korriban/k_wall2
desert/t_rockwall1 rift/blackrock2
korriban/os_sand yavin/dugdirt
hoth/ice desert/stucco_grime
cairn/basicltgray colors/gray
""".split()


def package(folders):
    materials, inputs = corpus(folders)
    folder = STATIC / "offline"
    folder.mkdir(exist_ok=True)
    records = []
    for material in materials:
        shader = material["shader"]
        key = shader.removeprefix("textures/")
        record = dict(shader=shader, category=material["category"])
        for kind in ("diffuse", "nh", "n"):
            if kind not in material or (kind != "diffuse" and key not in STARTERS):
                continue
            path, entry = inputs[material[kind]]
            if entry:
                if key == "desert/crate2_lid" and kind == "nh":
                    continue  # Already embedded in the page.
                # Preserve the archive's original payload and compression.
                with ZipFile(path) as archive:
                    info = archive.getinfo(entry)
                    method, length = info.compress_type, info.file_size
                    if method not in (0, 8):
                        raise ValueError(f"Unsupported compression in {entry}")
                with path.open("rb") as stream:
                    stream.seek(info.header_offset + 26)
                    name_len, extra_len = struct.unpack("<HH", stream.read(4))
                    stream.seek(name_len + extra_len, 1)
                    raw = stream.read(info.compress_size)
                name = Path(entry).name
            else:
                record["thumb"] = path.relative_to(STATIC).as_posix()
                if key in ("quicktrip/qt_wall_insets", "desert/crate2_lid"):
                    continue
                raw = path.read_bytes()
                method, length, name = 0, len(raw), path.name
            dest = folder / (key.replace("/", "--") + "-" + kind + ".js")
            payload = b'document.currentScript.payload="' + base64.b64encode(raw) + b'";\n'
            if not dest.exists() or dest.read_bytes() != payload:
                dest.write_bytes(payload)
            record[kind] = dict(name=name, script="offline/"+dest.name, method=method, bytes=length)
        records.append(record)
    catalog = {"starters": ["textures/"+key for key in STARTERS], "materials": records}
    (STATIC / "catalog.js").write_text("globalThis.HmmCatalog=" + json.dumps(catalog, indent=2) + ";\n", encoding="utf8")
    print(f"{len(records)} materials, {len(STARTERS)} starters")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, default=Path("C:/Games/JK Assets/JKA/base"))
    package([parser.parse_args().assets])
