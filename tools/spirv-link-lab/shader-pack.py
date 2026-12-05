#!/usr/bin/env python3
"""Build/install an exact-build Vulkan SPIR-V replay pack from a private capture.

Trusted release/developer artifacts only. Not a shader importer or a driver
pipeline cache. Exact original cache record checks are performed by the HAL.
The zip is compressed for distribution; installed blobs are random-access raw
SPIR-V. Identical blobs are stored only once even when many keys use them.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import tempfile
import zipfile

MAGIC = b'DJK shader pack v1\n'
MAX_KEY = 4 << 20
MAX_PAYLOAD = 64 << 20
MAX_TOTAL = 512 << 20
MAX_FILES = 50000
MAX_MANIFEST = 16 << 20
SOURCE_NAME = re.compile(r'src-[0-9a-f]{32}\.djkkey\Z')
STAGE_NAME = re.compile(r'[0-9a-f]{32}\.djkspv\Z')
SOURCE_ID = re.compile(rb'\|"([0-9a-f]{32})-([0-9a-f]{56})"\|')
PACK_NAME = re.compile(r'(?:format|sources/src-[0-9a-f]{32}\.djkkey|records/[0-9a-f]{32}\.djkspv|blobs/[0-9a-f]{64}\.spv)\Z')


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path, cap):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f'not a regular file: {path}')
    with path.open('rb') as f:
        data = f.read(cap + 1)
    if len(data) > cap:
        raise ValueError(f'oversize: {path}')
    return data


def parse(data, magic, cap):
    if len(data) < 40 or data[:8] != magic:
        raise ValueError('invalid cache record magic/length')
    key_len, payload_len = struct.unpack_from('<QQ', data, 8)
    end = 24 + key_len
    if key_len > MAX_KEY or payload_len > cap or len(data) != end + payload_len + 16:
        raise ValueError('invalid cache record lengths')
    return data[24:end], data[end:end + payload_len], data[:end], data[-16:]


def spv_header(data):
    if len(data) < 20 or len(data) % 4 or data[:4] != b'\x03\x02\x23\x07':
        raise ValueError('invalid SPIR-V payload')
    # Basic structural check only; compiler output and Vulkan validation are
    # separate. Exact Rust record checksum is retained and checked on replay.
    i = 20
    while i < len(data):
        word, = struct.unpack_from('<I', data, i)
        count = word >> 16
        if count == 0 or i + 4 * count > len(data):
            raise ValueError('invalid SPIR-V instruction length')
        i += 4 * count


def zip_write(archive, name, data):
    info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = 0o644 << 16
    archive.writestr(info, data, compresslevel=9)


def build(cache, output, compiler=None):
    cache = cache.resolve()
    if (cache / 'djk-spv-v3').is_dir():
        cache = cache / 'djk-spv-v3'
    if not cache.is_dir():
        raise ValueError('cache directory missing')
    output = output.resolve()
    if output.is_relative_to(cache):
        raise ValueError('write pack outside capture directory')
    if output.exists():
        raise ValueError('output already exists; use a new path')
    output.parent.mkdir(parents=True, exist_ok=True)
    files = {}
    sources = {}
    blobs = {}
    used_sources = set()
    skipped = 0
    stage_payload_bytes = 0
    library_payload_bytes = 0
    stage_records = library_records = 0
    total = 0
    # Only exact names owned by the private cache are considered. Skip orphaned
    # stage keys; they cannot replay without their source manifest.
    for path in sorted(cache.iterdir()):
        if not SOURCE_NAME.fullmatch(path.name):
            continue
        raw = read(path, MAX_KEY + 68)
        key, token, _, _ = parse(raw, b'DJKSRC03', 28)
        if len(token) != 28 or not key.startswith(b'source-v3|'):
            raise ValueError(f'invalid source manifest: {path}')
        sources[(path.name[4:-7], token.hex())] = path
        if len(sources) > MAX_FILES:
            raise ValueError('source count budget exceeded')
    with tempfile.TemporaryDirectory(prefix='.djk-pack-', dir=output.parent) as tmp:
        temp = Path(tmp) / 'pack.zip'
        with zipfile.ZipFile(temp, 'w') as archive:
            def add(name, data):
                nonlocal total
                if not PACK_NAME.fullmatch(name) or name in files:
                    raise ValueError(f'invalid or repeated pack member: {name}')
                total += len(data)
                if total > MAX_TOTAL or len(files) >= MAX_FILES:
                    raise ValueError('pack budget exceeded; reduce coverage set')
                files[name] = {'bytes': len(data), 'sha256': digest(data)}
                zip_write(archive, name, data)
            add('format', MAGIC)
            for path in sorted(cache.iterdir()):
                if not STAGE_NAME.fullmatch(path.name):
                    continue
                raw = read(path, MAX_KEY + MAX_PAYLOAD + 40)
                key, data, header, checksum = parse(raw, b'DJKSPV03', MAX_PAYLOAD)
                stage = key.startswith(b'stage-v3|')
                library = key.startswith(b'library-v3|')
                if not (stage or library) or (compiler and key.split(b'|', 2)[1] != compiler.encode('ascii')):
                    skipped += 1
                    continue
                if stage:
                    match = SOURCE_ID.findall(key)
                    if len(match) != 1:
                        skipped += 1
                        continue
                    source_id = tuple(x.decode('ascii') for x in match[0])
                    source = sources.get(source_id)
                    if source is None:
                        skipped += 1
                        continue
                spv_header(data)
                sha = digest(data)
                if sha in blobs:
                    # Do not treat digest equality alone as content equality.
                    original = read(blobs[sha], MAX_KEY + MAX_PAYLOAD + 40)
                    if parse(original, b'DJKSPV03', MAX_PAYLOAD)[1] != data:
                        raise ValueError('capture changed or digest collision')
                else:
                    add(f'blobs/{sha}.spv', data)
                    blobs[sha] = path
                if stage and source_id not in used_sources:
                    source_data = read(source, MAX_KEY + 68)
                    _, token, _, _ = parse(source_data, b'DJKSRC03', 28)
                    if token.hex() != source_id[1]:
                        raise ValueError('source changed during packaging; stop game before capture export')
                    add(f'sources/{source.name}', source_data)
                    used_sources.add(source_id)
                # Rust reconstructs the original exact-key record, then checks
                # its original checksum. No new cache provenance is invented.
                add(f'records/{path.name}', b'DJKREF01' + sha.encode('ascii') + header + checksum)
                if stage:
                    stage_payload_bytes += len(data)
                    stage_records += 1
                else:
                    library_payload_bytes += len(data)
                    library_records += 1
            if not stage_records and not library_records:
                raise ValueError('no replayable records')
            manifest = {'format': 'djk-replay-pack-v1', 'entries': files,
                        'stage_records': stage_records, 'library_records': library_records, 'unique_blobs': len(blobs),
                        'stage_payload_bytes': stage_payload_bytes, 'library_payload_bytes': library_payload_bytes,
                        'unique_payload_bytes': sum(v['bytes'] for k, v in files.items() if k.startswith('blobs/')),
                        'installed_bytes': total, 'skipped_records': skipped}
            encoded = (json.dumps(manifest, sort_keys=True, indent=2) + '\n').encode()
            if len(encoded) > MAX_MANIFEST:
                raise ValueError('manifest exceeds budget')
            zip_write(archive, 'manifest.json', encoded)
        if output.exists():
            raise ValueError('output appeared during build')
        os.replace(temp, output)
    print(json.dumps({k: v for k, v in manifest.items() if k != 'entries'} | {'zip_bytes': output.stat().st_size}, indent=2))


def install(archive_path, destination):
    destination = destination.absolute()
    if destination.exists() or destination.is_symlink():
        raise ValueError('destination must be a new directory')
    destination.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(archive_path) as archive:
        infos = archive.infolist()
        names = [i.filename for i in infos]
        if len(names) > MAX_FILES + 1 or len(set(names)) != len(names) or 'manifest.json' not in names:
            raise ValueError('invalid archive member count or names')
        if any(name != 'manifest.json' and not PACK_NAME.fullmatch(name) for name in names):
            raise ValueError('unexpected archive member name')
        if archive.getinfo('manifest.json').file_size > MAX_MANIFEST:
            raise ValueError('oversize manifest')
        manifest = json.loads(archive.read('manifest.json'))
        entries = manifest['entries']
        if manifest['format'] != 'djk-replay-pack-v1' or set(entries) != set(names) - {'manifest.json'} or 'format' not in entries:
            raise ValueError('manifest and archive disagree')
        if sum(i.file_size for i in infos if i.filename != 'manifest.json') > MAX_TOTAL:
            raise ValueError('installed size budget exceeded')
        with tempfile.TemporaryDirectory(prefix='.djk-install-', dir=destination.parent) as tmp:
            root = Path(tmp) / 'pack'
            root.mkdir()
            for name, meta in entries.items():
                info = archive.getinfo(name)
                cap = MAX_PAYLOAD if name.startswith('blobs/') else MAX_KEY + 112
                if not 0 <= info.file_size <= cap or info.file_size != meta['bytes']:
                    raise ValueError(f'member size mismatch: {name}')
                data = archive.read(info)
                if len(data) != info.file_size or digest(data) != meta['sha256']:
                    raise ValueError(f'member digest mismatch: {name}')
                if name.startswith('blobs/'):
                    if name != f'blobs/{digest(data)}.spv':
                        raise ValueError('blob name does not match contents')
                    spv_header(data)
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            if (root / 'format').read_bytes() != MAGIC:
                raise ValueError('invalid format marker')
            # Check every reference can be reconstructed. Runtime also checks
            # the complete original Rust checksum and exact current-stage key.
            for path in (root / 'records').glob('*.djkspv'):
                data = read(path, MAX_KEY + 112)
                if len(data) < 112 or data[:8] != b'DJKREF01' or not re.fullmatch(rb'[0-9a-f]{64}', data[8:72]):
                    raise ValueError(f'invalid reference: {path.name}')
                blob = read(root / 'blobs' / (data[8:72].decode() + '.spv'), MAX_PAYLOAD)
                key, payload, _, _ = parse(data[72:-16] + blob + data[-16:], b'DJKSPV03', MAX_PAYLOAD)
                ids = SOURCE_ID.findall(key)
                if payload != blob:
                    raise ValueError('invalid replay record')
                if key.startswith(b'stage-v3|'):
                    if len(ids) != 1:
                        raise ValueError('invalid stage source identity')
                    stem, generation = (x.decode() for x in ids[0])
                    _, token, _, _ = parse(read(root / 'sources' / f'src-{stem}.djkkey', MAX_KEY + 68), b'DJKSRC03', 28)
                    if token.hex() != generation:
                        raise ValueError('source generation mismatch')
                elif not key.startswith(b'library-v3|'):
                    raise ValueError('invalid record key namespace')
            if destination.exists() or destination.is_symlink():
                raise ValueError('destination appeared during install')
            os.rename(root, destination)
    print(f'Installed trusted replay package: {destination}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='action', required=True)
    pack = sub.add_parser('build', help='stop game before exporting private stage cache')
    pack.add_argument('cache', type=Path)
    pack.add_argument('output', type=Path)
    pack.add_argument('--compiler', help='exact compiler fingerprint from [SPIRV CACHE] log')
    unpack = sub.add_parser('install', help='install trusted archive to a new read-only-by-convention directory')
    unpack.add_argument('archive', type=Path)
    unpack.add_argument('destination', type=Path)
    args = parser.parse_args()
    if args.action == 'build':
        if args.compiler and not re.fullmatch(r'[0-9a-f]{32}', args.compiler):
            parser.error('--compiler must be a 32-character lowercase hex fingerprint')
        build(args.cache, args.output, args.compiler)
    else:
        install(args.archive, args.destination)


if __name__ == '__main__':
    main()
