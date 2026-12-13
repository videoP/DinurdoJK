"""Read-only census of an existing DinurdoJK cache. Run with the game closed.

Counts file lengths, not filesystem allocation. Checks framing, sizes and SHA-256
content equality, not Rust checksums, shader validity or driver acceptance.
"""
import argparse
import struct
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
from struct import iter_unpack, unpack_from
import zlib


def slot_code(path):
    """Unmapped SPIR-V of a world_spirv/slang slot: legacy inline (code + 32-byte
    checksum) or a DJKSPVR1 reference to a deflated blobs/<sha256>.spvz."""
    blob = path.read_bytes()
    if len(blob) == 72 and blob.startswith(b"DJKSPVR1"):
        try:
            code = zlib.decompress((path.parent / "blobs" / f"{blob[8:40].hex()}.spvz").read_bytes(), -15)
        except (OSError, zlib.error):
            return None
        return code if sha256(code).digest() == blob[8:40] else None
    return blob[:-32]


def shaders(root):
    for folder in (root, root / "slang"):
        outputs = Counter()
        by_entry = defaultdict(Counter)
        size = invalid = 0
        if folder != root:
            size = sum(p.stat().st_size for p in (folder / "blobs").glob("*.spvz"))
        for path in folder.glob("*.spv"):
            blob = path.read_bytes()
            size += len(blob)
            # Legacy: the last 32 bytes authenticate the input identity AND the code.
            code = slot_code(path) if folder != root else blob[:-32]
            if code is None or len(code) < 20 or len(code) % 4 or not code.startswith(b"\x03\x02#\x07"):
                invalid += 1
                continue
            key = sha256(code).digest(), len(code)
            outputs[key] += 1
            if folder != root:
                try:
                    lines = path.with_suffix(".key").read_text(encoding="utf-8").splitlines()
                except OSError:
                    lines = []
                entry = next((line[6:] for line in lines if line.startswith("entry=")), "?")
                by_entry[entry][key] += 1
        duplicate = sum(length * (n - 1) for (_, length), n in outputs.items())
        print(folder, dict(files=outputs.total() + invalid, bytes=size, invalid=invalid,
                           distinct=len(outputs), duplicate_code_bytes=duplicate), flush=True)
        for entry, codes in sorted(by_entry.items()):
            extra = sum(length * (n - 1) for (_, length), n in codes.items())
            if extra:
                print(entry, dict(files=codes.total(), distinct=len(codes), duplicate_code_bytes=extra))


def unpack_entry(blob, store):
    if blob.startswith(b"DJKVKC01"):
        _, size, count = unpack_from("<QQI", blob, 8)
        if not count or len(blob) != 36 + count * 16:
            raise ValueError("bad chunk table")
        parts = iter_unpack("<QQ", blob[28:-8])
        kind = "chunked"
    elif blob.startswith(b"DJKVKREF"):
        if len(blob) != 24:
            raise ValueError("bad reference")
        key, size = unpack_from("<QQ", blob, 8)
        parts = [(key, size)]
        kind = "whole"
    else:
        if len(blob) <= 8:
            raise ValueError("short inline data")
        return "inline", blob[:-8], []
    names, data = [], bytearray()
    for key, length in parts:
        name = f"{key:016x}-{length:016x}.bin"
        part = (store / name).read_bytes()
        if len(part) != length + 8:
            raise ValueError("bad payload length")
        names.append(name)
        data.extend(part[:-8])
    if len(data) != size:
        raise ValueError("bad reconstructed size")
    return kind, data, names


def binary_parts(path, data):
    scope = path.stem.split("-v1-", 1)[1].rsplit("-", 1)[0]
    pos = 1
    if not 1 <= data[0] <= 64:
        raise ValueError("bad part count")
    for _ in range(data[0]):
        length = data[pos]
        pos += 1
        if not 1 <= length <= 32:
            raise ValueError("bad key")
        key = data[pos:pos + length].hex()
        pos += length
        yield path.with_name(f"native-part-v1-{scope}-{key}.bin")
    if pos != len(data):
        raise ValueError("bad manifest")


def binaries(folder):
    store = folder / "payloads"
    sizes = {p.name: p.stat().st_size for p in store.glob("*.bin")}
    counts, formats = Counter(), Counter()
    used, needed, present = set(), {}, {}
    owners = defaultdict(set)
    chunked_outputs = {}
    key_bytes = logical = bad = 0
    for parent in [folder, *folder.glob("fs-*")]:
        for path in parent.glob("*.bin"):
            key_bytes += path.stat().st_size
            family = path.name.split("-v1-")[0] if "-v1-" in path.name else "legacy/other"
            counts[family] += 1
            try:
                kind, data, names = unpack_entry(path.read_bytes(), store)
                if family.startswith("native-") and family.endswith("pipeline"):
                    needed[path] = list(binary_parts(path, data))
                elif family == "native-part":
                    present[path] = len(data)
            except (OSError, ValueError, IndexError, struct.error):
                bad += 1
                continue
            formats[kind] += 1
            used.update(names)
            if kind == "chunked":
                logical += len(data)
                output = sha256(data).digest()
                chunked_outputs[output] = len(data)
                for name in names:
                    owners[name].add(output)
    # The HAL accepts old owner-scoped keys first, then a shared large part.
    def resolve(part):
        shared = folder / part.name
        if part not in present and present.get(shared, 0) >= 512 * 1024:
            return shared
        return part
    required = {resolve(p) for paths in needed.values() for p in paths}
    print(folder, dict(counts))
    print(dict(formats), dict(unreadable=bad, key_bytes=key_bytes,
          payload_files=len(sizes), payload_bytes=sum(sizes.values()),
          unreferenced_bytes=sum(sizes[n] for n in sizes.keys() - used)))
    print(dict(manifests=len(needed), missing_parts=sum(
        any(resolve(p) not in present for p in paths) for paths in needed.values()),
        unreferenced_part_keys=len(present.keys() - required),
        repeated_part_names=len(present) - len({p.name for p in present})))
    # One owner per distinct reconstructed output, even for repeated chunks
    # within one file or multiple keys pointing at identical complete data.
    print(dict(chunked_logical_bytes=logical, distinct_chunk_bytes=sum(sizes[n]-8 for n in owners),
          unique_chunked_outputs=len(chunked_outputs), unique_output_bytes=sum(chunked_outputs.values()),
          shared_across_outputs=sum(len(v) > 1 for v in owners.values()),
          cross_output_bytes_saved=sum((sizes[n]-8)*(len(v)-1) for n, v in owners.items())))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path, help="DinurdoJK/cache")
    parser.add_argument("--adapter", type=Path, help="override the Vulkan adapter directory")
    args = parser.parse_args()
    if not args.cache.is_dir() or (args.adapter and not args.adapter.is_dir()):
        parser.error("expected existing cache and adapter directories")
    shaders(args.cache / "world_spirv")
    for directory in ([args.adapter] if args.adapter else (args.cache / "vulkan").iterdir()):
        if directory.is_dir():
            binaries(directory)
