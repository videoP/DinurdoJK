#!/usr/bin/env python3
"""WP08 source discovery, not a proof of live pipeline coverage.

Run from the full game checkout. Each discovered declaration is a candidate;
consuming Rust call sites, generated variants and feature gates require review.
Family records are retained verbatim, with missing/duplicate IDs flagged. Never
use this report as a runtime native artifact allowlist.
"""
import argparse
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

FAMILIES = ('bsp', 'models', 'lighting', 'water', 'sky_weather', 'effects', 'post_ui')
# Covers attributes before or after @stage, including multiline workgroup sizes.
ENTRY = re.compile(r'@(?P<stage>vertex|fragment|compute|mesh|task)\b(?:(?:\s|@\w+(?:\([^)]*\))?))*fn\s+(?P<entry>\w+)\s*\(')
LITERAL = re.compile(r'"([A-Za-z_][A-Za-z0-9_]*)"')
NATIVE_FRAGMENT = re.compile(r'\[SHADER COMPILER\] fragment=slang vs=(\w+) fs=(\w+) ')
ENCODED_ARTIFACT = re.compile(r'\[WORLD SLANG ENCODED\] entry=(\w+) shader_cache_hit=(true|false)')
NATIVE_ARTIFACT = re.compile(r'\[WORLD SLANG FRAGMENT\] route=(\w+) entry=(\w+) shader_cache_hit=(true|false)')


def runtime_report(path):
    naga = Counter()
    native_fragments = Counter()
    artifacts = Counter()
    fallbacks = []
    strict_blocks = []
    with path.open(encoding='utf-8', errors='replace') as handle:
        for line in handle:
            if marker := line.partition('[NAGA] ')[2]:
                naga[marker.strip()] += 1
            if match := NATIVE_FRAGMENT.search(line):
                native_fragments[match.groups()] += 1
            if match := NATIVE_ARTIFACT.search(line):
                artifacts[match.groups()] += 1
            elif match := ENCODED_ARTIFACT.search(line):
                artifacts[('encoded', *match.groups())] += 1
            if marker := line.partition('[SHADER COMPILER FALLBACK] ')[2]:
                fallbacks.append(marker.strip())
            if marker := line.partition('[SLANG STRICT] ')[2]:
                strict_blocks.append(marker.strip())
    return {
        'trace': str(path),
        'native_fragment_pipeline_requests': [
            dict(vertex=vertex, fragment=fragment, logged_requests=count)
            for (vertex, fragment), count in sorted(native_fragments.items())
        ],
        'fragment_artifacts': [
            dict(route=route, entry=entry, cache_hit=hit == 'true', logged_requests=count)
            for (route, entry, hit), count in sorted(artifacts.items())
        ],
        'naga_invocations': dict(naga.most_common()),
        'fallbacks': fallbacks,
        'strict_blocks': strict_blocks,
    }

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--root', type=Path, default=Path.cwd())
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--runtime-trace', type=Path, action='append', default=[],
        help='Attach evidence from r_pipelineTrace 1 and DINURDOJK_NAGA_TRACE=1. Repeat for multiple runs.')
    args = ap.parse_args()
    root = args.root.resolve()
    roots = [root / 'crates', root / 'vendor' / 'blue-water-sea-and-sky', root / 'vendor' / 'smaa-0.21.0', root / 'vendor' / 'dlss_wgpu-6.0.0', root / 'vendor' / 'bevy-solari-ris']
    def rel(p): return p.relative_to(root).as_posix()
    paths = sorted({p for r in roots if r.is_dir() for p in r.rglob('*') if p.is_file() and p.suffix in ('.rs', '.wgsl')})
    candidates, literals, source_refs = [], defaultdict(set), defaultdict(set)
    for path in paths:
        source = path.read_text(encoding='utf-8', errors='replace')
        name = rel(path)
        if path.suffix == '.rs':
            for m in LITERAL.finditer(source):
                literals[m[1]].add(name)
            for m in re.finditer(r'"([^"\n]*\.wgsl)"', source):
                source_refs[Path(m[1].replace('\\', '/')).name].add(name)
        for m in ENTRY.finditer(source):
            # Rust-embedded WGSL is a candidate, not necessarily a real shader.
            candidates.append(dict(source=name, line=source.count('\n', 0, m.start())+1, stage=m['stage'], entry=m['entry'], kind='wgsl' if path.suffix == '.wgsl' else 'rust-embedded-or-generated'))
    manifest = root / 'crates/jka-client-core/src/shader_modules/manifest.txt'
    templates = [] if not manifest.exists() else [x.strip() for x in manifest.read_text().splitlines() if x.strip() and not x.lstrip().startswith('#')]
    for row in candidates:
        row['entry_literal_refs'] = sorted(literals[row['entry']])
        row['source_basename_refs'] = sorted(source_refs[Path(row['source']).name])
        row['status'] = 'candidate: confirm consumer, generated variants and backend'
    claims, missing, malformed, duplicate_ids = {}, [], [], []
    ids = {}
    family_root = root / 'crates/jka-client-core/src/shader_modules/slang'
    for family in FAMILIES:
        path = family_root / family / 'port.json'
        if not path.exists():
            missing.append(family)
            continue
        try:
            data = json.loads(path.read_text(encoding='utf-8-sig'))
            entries = data if isinstance(data, list) else data.get('entries', data.get('ports'))
            if not isinstance(entries, list):
                raise ValueError('expected an entries/ports list; normalize family schema manually')
            claims[family] = entries
            for entry in entries:
                if not isinstance(entry, dict) or not isinstance(entry.get('id'), str):
                    malformed.append(f'{family}: entry missing string id')
                    continue
                key = entry['id']
                if key in ids:
                    duplicate_ids.append(dict(id=key, families=[ids[key], family]))
                ids[key] = family
        except (ValueError, OSError, AttributeError) as exc:
            malformed.append(f'{family}: {exc}')
    # Family schemas are intentionally not guessed: normalize consumer identity
    # as (source, entry, call_site, stage, variant conditions, backend) manually.
    result = dict(warning='Discovery only: name matches can be false positives; no declaration is assumed live or covered. Review generated entry points, inline WGSL, feature gates, mod paths and shared consumers.',
        roots=[rel(r) for r in roots if r.is_dir()], client_templates=templates,
        candidate_count=len(candidates), candidates=candidates,
        missing_family_handoffs=missing, malformed_family_records=malformed,
        duplicate_family_ids=duplicate_ids, family_records=claims)
    if args.runtime_trace:
        result['runtime_evidence'] = [runtime_report(path) for path in args.runtime_trace]
        result['runtime_evidence_limit'] = 'Counts describe logged events. Pipeline and artifact events do not establish draw coverage or image parity.'
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(f'{len(candidates)} candidate declarations, {len(templates)} client templates, {len(missing)} missing family manifests, {len(duplicate_ids)} duplicate IDs')

if __name__ == '__main__': main()
