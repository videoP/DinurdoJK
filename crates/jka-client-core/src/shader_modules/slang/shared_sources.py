#!/usr/bin/env python3
"""Factor repeated, byte-identical Slang declaration blocks into shared includes.

Only source storage changes. No translation, variant selection or compiler work.
Run after regenerating a family. Direct slangc can consume the include files;
embedded runtime sources are expanded by the Rust build helper before hashing.
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
from bsp_surface_source import expand_surface

ROOT = Path(__file__).resolve().parent
FAMILIES = {'bsp': 'bsp', 'water': 'water/composed', 'sky_weather': 'sky_weather/composed',
            'models': 'models', 'effects': 'effects', 'lighting': 'lighting',
            'passes': 'passes', 'post_ui': 'post_ui', 'sky_runtime': 'sky_weather'}
INCLUDE = re.compile(rb'^#include "(djk_shared/[a-zA-Z0-9_]+\.slang)"(?:\r?\n)$')
PUBLIC_INCLUDE = re.compile(rb'^#include "djk_public/([a-zA-Z0-9_]+\.slang)"(?:\r?\n)$')
NESTED = re.compile(rb'^#include "([a-zA-Z0-9_]+\.slang)"(?:\r?\n)$')
TOKENS = re.compile(rb'//[^\r\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|[{}();]|\n', re.S)


def expand(path: Path) -> bytes:
    """Expand family-local storage includes recursively, preserving original bytes.

    Shared modules may include siblings only; real compiler includes remain at
    the template level. No global search paths or runtime preprocessing.
    """
    directory = path.parent if path.parent.name == 'djk_shared' else path.parent / 'djk_shared'
    cache = {}
    def load(p, nested, stack):
        if p in stack:
            raise ValueError(f'cyclic shared include: {p}')
        raw = p.read_bytes()
        if not nested:
            raw = expand_surface(raw, p)
        if nested:
            raw = raw.replace(b'\r\n', b'\n')
            if b'\r' in raw or not raw.endswith(b'\n'):
                raise ValueError(f'invalid shared fragment: {p}')
        result = []
        for line in raw.splitlines(keepends=True):
            m = (NESTED if nested else INCLUDE).fullmatch(line)
            public_ref = PUBLIC_INCLUDE.fullmatch(line) if not nested and path.stem.endswith('_private') else None
            if m or public_ref:
                target = (ROOT/'bsp/djk_shared' if public_ref else p.parent if nested else directory) / Path((public_ref or m)[1].decode('ascii')).name
                if target.name in ('weather_cover.slang', 'weather_column.slang', 'weather_light.slang'):
                    target = ROOT/'bsp/djk_shared'/target.name
                if target not in cache:
                    cache[target] = load(target, True, (*stack, p))
                body = cache[target]
                result.append(body.replace(b'\n', b'\r\n') if line.endswith(b'\r\n') else body)
            elif (nested and b'#include' in line) or b'#include "djk_shared/' in line or b'djk_public/' in line:
                raise ValueError(f'malformed shared include in {p}')
            else:
                result.append(line)
        return b''.join(result)
    out = load(path, path.parent.name == 'djk_shared', ())
    # Mirror the legacy Ninja sampler replacement in shader_source_codegen.rs.
    marker = b'float4 weather_shelter_load(Texture2D<float4> field, int2 texel) {'
    if path.stem.endswith('_private') and marker in out:
        begin = out.index(marker)
        end = out.index(b'\n}', out.index(b'WeatherField weather_sample_field(', begin)) + 2
        out = out[:begin] + load(ROOT/'bsp/djk_shared/weather_cover.slang', True, ()) + out[end:]
    return out


def read_source(path: Path) -> str:
    """Python consumers historically used read_text() (universal newlines)."""
    return expand(path).decode('utf-8').replace('\r\n', '\n')


def blocks(text: bytes) -> list[bytes]:
    """Conservative top-level line spans; never split a declaration or #if.

    The generated dialect has no line splices or source-location macros. A
    file using either stays inline. Blank lines belong to the next declaration.
    """
    if re.search(rb'\\\r?\n|\b__(?:LINE|FILE|COUNTER|DATE|TIME)__\b|(?m:^\s*#line\b)', text):
        return [text]
    out = []
    start = line_start = 0
    brace = paren = conditional = 0
    # Process comments/strings as tokens so braces within them cannot split.
    for m in TOKENS.finditer(text):
        token = m[0]
        if token.startswith(b'/*') or token.startswith(b'"') or token.startswith(b"'"):
            # A multiline comment/string has no safe interior boundary.
            if b'\n' in token:
                line_start = m.start() + token.rfind(b'\n') + 1
            continue
        if token.startswith(b'//'):
            continue
        if token == b'\n':
            line = text[line_start:m.start()].strip()
            if re.match(rb'#\s*(?:if|ifdef|ifndef)\b', line): conditional += 1
            elif re.match(rb'#\s*endif\b', line): conditional -= 1
            if brace == paren == conditional == 0 and (line.endswith((b';', b'}')) or line.startswith(b'#')):
                out.append(text[start:m.end()]); start = m.end()
            line_start = m.end()
        elif token == b'{': brace += 1
        elif token == b'}': brace -= 1
        elif token == b'(': paren += 1
        elif token == b')': paren -= 1
        if min(brace, paren, conditional) < 0:
            return [text]
    if start < len(text): out.append(text[start:])
    if brace or paren or conditional: return [text]
    assert b''.join(out) == text
    return out


def normalized(block: bytes) -> bytes | None:
    if len(block) < 80 or not block.endswith(b'\n') or b'#include' in block or b'@djk-' in block:
        return None
    # Don't change mixed line endings, or split non-standalone chunks.
    if b'\r' in block and b'\r' in block.replace(b'\r\n', b''):
        return None
    if b'\r\n' in block and b'\n' in block.replace(b'\r\n', b''):
        return None
    return block.replace(b'\r\n', b'\n')


def slug(body: bytes) -> str:
    # Prefer a declaration name, not a generated numeric ID. Hash suffix only
    # disambiguates distinct variants of a declaration during initial factoring.
    for line in body.decode('utf-8').splitlines():
        line = line.strip()
        if not line or line.startswith(('//', '/*', '#', '[')):
            continue
        m = re.search(r'\b(struct|enum|interface)\s+(\w+)', line)
        if m: return m[2][:60]
        m = re.search(r'\b(\w+)\s*\(', line)
        if m: return m[1][:60]
        m = re.search(r'\b(\w+)\s*(?:=|;|\[)', line)
        if m: return m[1][:60]
    return 'declarations'


def factor(folder: Path) -> dict:
    paths = sorted(folder.glob('*.slang'))
    originals = {p: expand(p) for p in paths}
    # Keep small, already-shared BSP ABI/compatibility modules inline;
    # they are also consumed directly by other families and private builds.
    chunks = {p: blocks(s) if folder.name != 'bsp' or len(s) >= 40000 else [s]
              for p, s in originals.items()}
    consumers = defaultdict(set)
    for p, parts in chunks.items():
        for part in parts:
            key = normalized(part)
            if key is not None: consumers[key].add(p.name)
    # Merge neighboring declarations with identical consumer sets. Only extract
    # runs that really recur verbatim; no approximate matching or substitutions.
    runs = {}
    for p, parts in chunks.items():
        result = []
        current = b''
        prev = None
        for part in parts:
            key = normalized(part)
            users = frozenset(consumers[key]) if key is not None else frozenset()
            sig = (users, part.endswith(b'\r\n')) if len(users) >= 2 else None
            if sig is None or sig != prev:
                if current: result.append(current); current = b''
            if sig is None: result.append(part)
            else: current += part
            prev = sig
        if current: result.append(current)
        runs[p] = result
    usage = Counter(normalized(b) for parts in runs.values() for b in parts if normalized(b) is not None)
    shared = {}
    templates = {}
    for p, parts in runs.items():
        result = []
        for part in parts:
            key = normalized(part)
            if key is not None and usage[key] >= 2 and (usage[key]-1)*len(key) > usage[key]*100:
                name = slug(key) + '_' + hashlib.sha256(key).hexdigest()[:12] + '.slang'
                if name in shared and shared[name] != key: raise ValueError('fragment name collision')
                shared[name] = key
                line = f'#include "djk_shared/{name}"'.encode() + (b'\r\n' if part.endswith(b'\r\n') else b'\n')
                result.append(line)
            else: result.append(part)
        templates[p] = b''.join(result)
    # Prove exact reconstruction before touching any input file.
    for p, data in templates.items():
        restored = b''.join((shared[Path(m[1].decode()).name].replace(b'\n', b'\r\n') if line.endswith(b'\r\n') else shared[Path(m[1].decode()).name]) if (m := INCLUDE.fullmatch(line)) else line for line in data.splitlines(keepends=True))
        if restored != originals[p]: raise ValueError(f'non-identical reconstruction: {p}')
    dest = folder / 'djk_shared'
    dest.mkdir(exist_ok=True)
    for name, data in shared.items(): (dest/name).write_bytes(data)
    for p, data in templates.items(): p.write_bytes(data)
    for p in dest.glob('*.slang'):
        if p.name not in shared: p.unlink()
    for p, old in originals.items():
        if expand(p) != old: raise ValueError(f'post-write mismatch: {p}')
    return {'templates':len(paths), 'fragments':len(shared), 'original_bytes':sum(map(len,originals.values())), 'stored_bytes':sum(map(len,templates.values()))+sum(map(len,shared.values()))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('family', choices=[*FAMILIES, 'all'])
    parser.add_argument('--factor', action='store_true', help='Rewrite family with shared source; otherwise report expanded sizes')
    parser.add_argument('--reset-layout', action='store_true', help='Explicitly allow --factor to replace hand-named shared modules; review the diff')
    parser.add_argument('--stage', type=Path, help='Write an independent expanded Slang source tree for offline compilation')
    parser.add_argument('--expand', type=Path, help='Write expanded source to stdout for one template')
    parser.add_argument('--verify-baseline', type=Path, help='Compare expanded sources with a migration SHA-256 inventory')
    args = parser.parse_args()
    if args.stage:
        # Independent offline tree: keep the original relative include topology,
        # but never modify the source checkout or stage storage-only modules.
        dest = args.stage.resolve()
        if dest == ROOT or ROOT in dest.parents or dest in ROOT.parents:
            parser.error('stage must be outside the source library')
        if dest.exists() and any(dest.iterdir()):
            parser.error('stage destination must be empty')
        for path in ROOT.rglob('*.slang'):
            if path.parent.name == 'djk_shared': continue
            target = dest / path.relative_to(ROOT)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(expand(path))
        print(f'Expanded offline source tree: {dest}')
        return
    if args.expand:
        import sys
        sys.stdout.buffer.write(expand(args.expand)); return
    if args.verify_baseline:
        rows = json.loads(args.verify_baseline.read_text(encoding='utf-8'))
        exact = normalized_only = 0
        for row in rows:
            if args.family != 'all' and Path(row['path']).parent.as_posix() != FAMILIES[args.family]: continue
            data = expand(ROOT / row['path'])
            if hashlib.sha256(data).hexdigest() == row['sha256']:
                exact += 1
            elif hashlib.sha256(data.replace(b'\r\n', b'\n')).hexdigest() == row['sha256_lf']:
                normalized_only += 1
            else:
                raise SystemExit(f"Expanded source mismatch: {row['path']}")
        if not exact + normalized_only: raise SystemExit('No baseline records matched')
        print(f'PASS: {exact} byte-exact; {normalized_only} equivalent with checkout newline normalization')
        return
    for family in FAMILIES if args.family == 'all' else [args.family]:
        folder = ROOT / FAMILIES[family]
        if args.factor and (folder/'djk_shared/bsp_surface_family.slang').exists():
            raise SystemExit("BSP surface family is hand-maintained; do not run automatic factoring")
        if args.factor and not args.reset_layout and (any('__' in p.stem for p in (folder/'djk_shared').glob('*.slang')) or (folder/'djk_shared/model_surface_family.slang').exists()):
            parser.error(f'{family}: named modules would be replaced; use --reset-layout only for a deliberate regeneration')
        result = factor(folder) if args.factor else {'templates': len(list(folder.glob('*.slang'))), 'expanded_bytes':sum(len(expand(p)) for p in folder.glob('*.slang'))}
        print(f'{family}: {json.dumps(result)}')

if __name__ == '__main__': main()
