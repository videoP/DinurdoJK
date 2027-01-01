#!/usr/bin/env python3
"""Download the pinned Slang release and extract the two libraries the client loads.

Usage: fetch_slang_runtime.py <linux-x86_64|macos-arm64|macos-x86_64> <out dir>

The client requires build tag 2026.8 exactly (crates/jka-client-base
slang_runtime.rs). Windows is staged by the release workflow itself.
"""
import hashlib
import io
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

VERSION = '2026.8'
BASE = f'https://github.com/shader-slang/slang/releases/download/v{VERSION}/slang-{VERSION}-'

# platform -> (archive, published SHA-256, {installed name: archive member})
PLATFORMS = {
    'linux-x86_64': (
        'linux-x86_64-glibc-2.27.zip',
        'df1caf7ba7f3f435a17d82a7919839b054b1ce87c83a90fe62e3962c5cfb73c4',
        {'libslang-compiler.so': f'lib/libslang-compiler.so.0.{VERSION}',
         f'libslang-glslang-{VERSION}.so': f'lib/libslang-glslang-{VERSION}.so'},
    ),
    'macos-arm64': (
        'macos-aarch64.zip',
        'e182d44b403f3e5d78d66e7608cf6db1b81119883426fa9cc30f6af70c7ed554',
        {'libslang-compiler.dylib': f'lib/libslang-compiler.0.{VERSION}.dylib',
         f'libslang-glslang-{VERSION}.dylib': f'lib/libslang-glslang-{VERSION}.dylib'},
    ),
    'macos-x86_64': (
        'macos-x86_64.zip',
        'b2ae6d712134c7d1c841261f1606f51fa3474895598672887a1a951a58759245',
        {'libslang-compiler.dylib': f'lib/libslang-compiler.0.{VERSION}.dylib',
         f'libslang-glslang-{VERSION}.dylib': f'lib/libslang-glslang-{VERSION}.dylib'},
    ),
}


def download(url: str) -> bytes:
    for attempt in range(1, 4):
        try:
            with urllib.request.urlopen(url, timeout=600) as response:
                return response.read()
        except OSError:
            if attempt == 3:
                raise
            print(f'Slang download attempt {attempt} failed; retrying', file=sys.stderr)
            time.sleep(2 * attempt)


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in PLATFORMS:
        raise SystemExit(__doc__)
    archive, expected, members = PLATFORMS[sys.argv[1]]
    data = download(BASE + archive)
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        raise SystemExit(f'Slang archive SHA-256 mismatch: expected {expected}, got {actual}')
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as source:
        for name, member in members.items():
            library = source.read(member)
            if len(library) < 1_000_000:
                raise SystemExit(f'Pinned Slang archive is truncated: {member}')
            (out / name).write_bytes(library)
    print(f'Staged checksum-verified Slang {VERSION} libraries in {out}')


if __name__ == '__main__':
    main()
