#!/usr/bin/env python3
"""Deduplicate actual Vulkan SPIR-V captures, report sizes and build a portable-bytecode archive.

This is an offline size/coverage experiment, NOT a runtime loader. It does not
imply that a binary matches another GPU's enabled features or a pipeline layout.
The original instructions are never rewritten. A ZIP permits per-blob loading;
optional solid tar.zst provides a lower-bound-style distribution comparison.
"""
import argparse
import collections
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tarfile
import tempfile
import zipfile

MAX_MODULE = 64 << 20
MODELS = {0: 'vertex', 1: 'tess_control', 2: 'tess_eval', 3: 'geometry',
          4: 'fragment', 5: 'compute', 5267: 'task_nv', 5268: 'mesh_nv',
          5313: 'raygen', 5314: 'intersection', 5315: 'any_hit', 5316: 'closest_hit',
          5317: 'miss', 5318: 'callable', 5364: 'task', 5365: 'mesh'}


def metadata(data):
    if not 20 <= len(data) <= MAX_MODULE or len(data) % 4:
        raise ValueError('bad SPIR-V length')
    magic, version, generator, bound, schema = struct.unpack_from('<5I', data)
    if magic != 0x07230203 or schema != 0 or not bound:
        raise ValueError('bad SPIR-V header')
    offset = 20
    entries = []
    while offset < len(data):
        word, = struct.unpack_from('<I', data, offset)
        count, op = word >> 16, word & 0xffff
        end = offset + count * 4
        if not count or end > len(data):
            raise ValueError('bad SPIR-V instruction size')
        if op == 15:  # OpEntryPoint
            if count < 4:
                raise ValueError('bad OpEntryPoint')
            model, = struct.unpack_from('<I', data, offset + 4)
            name, sep, _ = data[offset + 12:end].partition(b'\0')
            if not sep:
                raise ValueError('unterminated OpEntryPoint name')
            entries.append({'stage': MODELS.get(model, f'model_{model}'),
                            'entry': name.decode('utf-8', 'strict')})
        offset = end
    if not entries:
        raise ValueError('no executable entry point')
    return {'version': f'{(version >> 16) & 255}.{(version >> 8) & 255}',
            'generator': generator, 'entries': entries}


def read(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f'not a regular capture: {path}')
    with path.open('rb') as stream:
        data = stream.read(MAX_MODULE + 1)
    if len(data) > MAX_MODULE:
        raise ValueError(f'oversized capture: {path}')
    return data


def zip_entry(z, name, data):
    info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = 0o644 << 16
    z.writestr(info, data, compresslevel=9)


def tar_entry(t, name, data):
    info = tarfile.TarInfo(name)
    info.size, info.mode, info.mtime = len(data), 0o644, 0
    t.addfile(info, io.BytesIO(data))


def load_verified(item):
    data = read(item['path'])
    if len(data) != item['bytes'] or hashlib.sha256(data).hexdigest() != item['sha256']:
        raise ValueError(f"capture changed while packaging: {item['path']}")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directories', nargs='+', type=Path, help='capture directories or their parent (djk-inventory-v1)')
    p.add_argument('--output', required=True, type=Path, help='deduplicated ZIP output')
    p.add_argument('--solid-zstd', type=Path, help='optional tar.zst output (requires zstd CLI)')
    p.add_argument('--max-input-mib', type=int, default=2048)
    args = p.parse_args()
    if args.max_input_mib < 1:
        p.error('--max-input-mib must be positive')
    output = args.output.resolve()
    solid = args.solid_zstd.resolve() if args.solid_zstd else None
    if solid and (solid == output or not shutil.which('zstd')):
        p.error('solid output needs a separate path and the zstd executable')
    paths = set()
    for directory in args.directories:
        child = directory / 'djk-inventory-v1'
        directory = child if child.is_dir() else directory
        if not directory.is_dir():
            p.error(f'not a directory: {directory}')
        for path in directory.glob('*.spv'):
            if path.is_symlink():
                p.error(f'capture must not be a symlink: {path}')
            paths.add(path.resolve())
    if not paths:
        p.error('no .spv captures found; run inventory mode first')
    if output in paths or solid in paths:
        p.error('output must not overwrite a capture')
    raw = 0
    items = {}
    for path in sorted(paths):
        data = read(path)
        raw += len(data)
        if raw > args.max_input_mib << 20:
            p.error('input budget exceeded; increase --max-input-mib explicitly')
        digest = hashlib.sha256(data).hexdigest()
        if digest in items:
            if load_verified(items[digest]) != data:
                raise ValueError('SHA-256 collision')
            items[digest]['copies'] += 1
            continue
        items[digest] = {'path': path, 'sha256': digest, 'bytes': len(data),
                         'copies': 1, **metadata(data)}
    ordered = [items[d] for d in sorted(items)]
    stages = collections.Counter(entry['stage'] for item in ordered for entry in item['entries'])
    unique_bytes = sum(item['bytes'] for item in ordered)
    manifest = {'format': 'djk-inventory-pack-v1', 'runtime_loader': False,
                'note': 'Observed shader modules, not a complete permutation set or driver binaries.',
                'input_files': len(paths), 'input_bytes': raw,
                'unique_modules': len(ordered), 'unique_bytes': unique_bytes,
                'entry_points_by_stage': dict(sorted(stages.items())),
                'modules': [{k: v for k, v in item.items() if k != 'path'} for item in ordered]}
    manifest_bytes = (json.dumps(manifest, sort_keys=True, indent=2) + '\n').encode()
    output.parent.mkdir(parents=True, exist_ok=True)
    # Staging inside each output parent keeps replace atomic on that filesystem.
    with tempfile.TemporaryDirectory(prefix='.djk-pack-', dir=output.parent) as directory:
        zip_path = Path(directory) / 'pack.zip'
        with zipfile.ZipFile(zip_path, 'w') as z:
            zip_entry(z, 'manifest.json', manifest_bytes)
            for item in ordered:
                zip_entry(z, f"blobs/{item['sha256']}.spv", load_verified(item))
        os.replace(zip_path, output)
    sizes = {'capture_bytes': raw, 'deduplicated_bytes': unique_bytes,
             'zip_bytes': output.stat().st_size, 'unique_modules': len(ordered)}
    if solid:
        solid.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='.djk-pack-', dir=solid.parent) as directory:
            tar_path = Path(directory) / 'pack.tar'
            temp_zst = Path(directory) / 'pack.tar.zst'
            with tarfile.open(tar_path, 'w', format=tarfile.USTAR_FORMAT) as tar:
                tar_entry(tar, 'manifest.json', manifest_bytes)
                for item in ordered:
                    tar_entry(tar, f"blobs/{item['sha256']}.spv", load_verified(item))
            subprocess.run(['zstd', '-q', '-19', '-T1', str(tar_path), '-o', str(temp_zst)], check=True)
            os.replace(temp_zst, solid)
        sizes['solid_zstd_bytes'] = solid.stat().st_size
    print(json.dumps(sizes, indent=2))
    print('Archive size only; no claim of runtime compatibility, complete coverage, or FPS improvement.')


if __name__ == '__main__':
    main()
