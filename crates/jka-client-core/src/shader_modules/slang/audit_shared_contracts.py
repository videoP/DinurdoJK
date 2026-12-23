#!/usr/bin/env python3
"""Read-only source identity/ABI leads; never infer semantic or runtime equivalence.

Reports exact expanded source aliases, flat struct declaration spellings and
cross-family shared-leaf duplicates. The same spelling can still depend on
other types, aliases, packing rules or preprocessor context. Private provider
sources and compiler reflection are not available to this static audit.
"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
from shared_sources import expand
from models.model_variant_source import project, VARIANTS

ROOT = Path(__file__).resolve().parent
COMMENT_OR_STRING = re.compile(rb'//[^\r\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'', re.S)
STRUCT = re.compile(rb'\bstruct\s+([A-Za-z_]\w*)\s*\{([^{}]*)\}\s*;', re.S)
TOKEN = re.compile(rb'[A-Za-z_]\w*|\d+(?:\.\d+)?|[^\s]')


def digest(data):
    return hashlib.sha256(data).hexdigest()


def report(root):
    source_aliases = defaultdict(list)
    struct_shapes = defaultdict(lambda: defaultdict(set))
    leaves = defaultdict(list)
    for path in sorted(root.rglob('*.slang')):
        rel = path.relative_to(root).as_posix()
        if path.parent.name == 'djk_shared':
            data = path.read_bytes().replace(b'\r\n', b'\n')
            if b'#include' not in data:
                leaves[data].append(rel)
            continue
        data = expand(path)
        source_aliases[digest(data)].append(rel)
        # Remove comments and strings to avoid accidental struct detection.
        # This is a textual inventory, not a Slang grammar or ABI proof.
        # Analyze active declarations, not mutually exclusive family branches.
        active = project(data.decode('utf-8'), path.stem).encode('utf-8') if path.parent.name == 'models' and path.stem in VARIANTS else data
        clean = COMMENT_OR_STRING.sub(b' ', active)
        for m in STRUCT.finditer(clean):
            name = m[1].decode('ascii')
            spelling = b' '.join(TOKEN.findall(m[2]))
            struct_shapes[name][spelling].add(rel)
    cross = []
    for data, files in leaves.items():
        families = {str(Path(p).parent) for p in files}
        if len(families) > 1:
            cross.append({'sha256': digest(data), 'bytes': len(data), 'paths': files,
                          'maximum_repeated_payload_bytes': len(data)*(len(files)-1)})
    structs = []
    for name, shapes in sorted(struct_shapes.items()):
        families = {p.split('/')[0] for paths in shapes.values() for p in paths}
        if len(families) < 2:
            continue
        structs.append({'name': name, 'distinct_textual_shapes': len(shapes),
                        'families': sorted(families),
                        'shapes': [{'sha256': digest(k), 'textual_body': k.decode('utf-8', errors='replace'),
                                    'paths': sorted(v)} for k, v in sorted(shapes.items())]})
    aliases = [{'sha256': k, 'paths': v} for k,v in sorted(source_aliases.items()) if len(v)>1]
    return {'scope': 'static public Slang library only; not ABI proof or dead-code proof',
            'original_templates': sum(map(len, source_aliases.values())),
            'exact_expanded_alias_groups': aliases,
            'cross_family_exact_leaf_groups': sorted(cross,key=lambda x:x['sha256']),
            'cross_family_flat_struct_names': structs}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    r = report(ROOT)
    args.out.write_text(json.dumps(r, indent=2)+'\n', encoding='utf-8')
    leaves = r['cross_family_exact_leaf_groups']
    aliases = r['exact_expanded_alias_groups']
    shapes = r['cross_family_flat_struct_names']
    print(f"{r['original_templates']} templates; {len(aliases)} exact expanded alias groups; "
          f"{len(leaves)} cross-family exact leaf groups ({sum(x['maximum_repeated_payload_bytes'] for x in leaves)} repeated payload bytes); "
          f"{len(shapes)} cross-family flat struct names, {sum(x['distinct_textual_shapes']>1 for x in shapes)} with multiple spellings")


if __name__ == '__main__':
    main()
