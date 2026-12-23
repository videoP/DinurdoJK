#!/usr/bin/env python3
"""Migration comparison for the six model raster templates, not numerical/ABI proof."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
from model_variant_source import VARIANTS, read_source
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from shared_sources import blocks, expand

ROOT = Path(__file__).resolve().parent
LIBRARY = Path('crates/jka-client-core/src/shader_modules/slang/models')
COMMENT = re.compile(r'//[^\n]*|/\*.*?\*/', re.S)
TOKEN = re.compile(r'\w+|[^\s]')


def declarations(text):
    result = {}
    for chunk in blocks(text.encode('utf-8')):
        clean = COMMENT.sub('', chunk.decode('utf-8')).strip()
        if not clean:
            continue
        # Keep the entire declaration, including attributes, types, array
        # dimensions, semantics, resources and function body, in the digest.
        body = re.sub(r'^\[shader\("\w+"\)\]\s*', '', clean)
        if (m := re.match(r'\w+\s+(\w+)\s*\(', body)):
            key = 'function:' + m[1]
        elif (m := re.match(r'struct\s+(\w+)', clean)):
            key = 'struct:' + m[1]
        elif (m := re.search(r'\b(\w+)\s*:\s*register\(', clean)):
            key = 'binding:' + m[1]
        elif (m := re.search(r'\b(\w+)\s*=', clean)):
            key = 'constant:' + m[1]
        elif (m := re.match(r'#ifndef\s+(\w+)', clean)):
            key = 'directive:' + m[1]
        else:
            raise ValueError('Unrecognized declaration: ' + clean[:160])
        if key in result:
            raise ValueError('Duplicate declaration: ' + key)
        result[key] = hashlib.sha256(' '.join(TOKEN.findall(clean)).encode()).hexdigest()
    return result


def compare(baseline, candidate):
    old_manifest = json.loads((baseline/'port.json').read_text())
    new_manifest = json.loads((candidate/'port.json').read_text())
    for key in old_manifest:
        if key != 'sources' and old_manifest[key] != new_manifest[key]:
            raise ValueError('Unexpected manifest change: ' + key)
    total_entries = 0
    for stem, (skinned, encoded, glass) in VARIANTS.items():
        old = expand(baseline/(stem+'.slang')).decode().replace('\r\n','\n')
        new = read_source(candidate/(stem+'.slang'))
        a, b = declarations(old), declarations(new)
        added = set() if glass else {'model_capture_alpha', 'disintegration_shaded_color', 'model_surface_color'}
        if not glass and not skinned:
            added |= {'model_brightness', 'immersion_wetness', 'shaded_color'}
        changed = set() if glass else {'lit_color', 'masked_color'}
        if not glass and not encoded:
            changed.add('fs_main')
        added = {'function:'+k for k in added}
        changed = {'function:'+k for k in changed}
        assert not (a.keys()-b.keys()), (stem, 'removed', a.keys()-b.keys())
        assert b.keys()-a.keys() == added, (stem, 'added', b.keys()-a.keys(), added)
        actual = {k for k in a.keys()&b.keys() if a[k] != b[k]}
        assert actual == changed, (stem, 'changed', actual, changed)
        entries = lambda s: set(re.findall(r'\[shader\("(vertex|fragment|compute)"\)\]\s*\w+\s+(\w+)\(',s))
        expected = {(e['stage'], e['entry']) for e in new_manifest['entries'] if e.get('slang_source')==stem+'.slang' and e['status']=='ported'}
        assert entries(new) == entries(old) == expected, stem
        total_entries += len(expected)
        print(f'{stem}: {len(expected)} entries, {len(a)-len(changed)} unchanged declarations, {len(changed)} reviewed function edits, {len(added)} new helpers')
    for p in baseline.glob('*.slang'):
        if p.stem not in VARIANTS:
            assert expand(p) == expand(candidate/p.name), p.name
    print(f'PASS: {total_entries} raster entries; six other model/compute/transfer templates byte-identical; recipe and route records unchanged.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--baseline', required=True, type=Path, help='Phase 5 repository root (or its models directory)')
    args = parser.parse_args()
    baseline = args.baseline.resolve()
    if (baseline/LIBRARY).is_dir(): baseline /= LIBRARY
    compare(baseline, ROOT)

if __name__ == '__main__': main()
