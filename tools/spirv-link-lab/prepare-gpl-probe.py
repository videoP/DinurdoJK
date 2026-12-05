"""Select compatible BSP bytecode from an installed Phase 6 capture pack."""

import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import re
import struct


def reflect(data):
    words = struct.unpack(f'<{len(data) // 4}I', data)
    if words[0] != 0x07230203:
        raise ValueError('Invalid SPIR-V magic')
    types, decorations, variables = {}, defaultdict(dict), []
    offset = 5
    while offset < len(words):
        count, opcode = words[offset] >> 16, words[offset] & 0xffff
        if not count or offset + count > len(words):
            raise ValueError('Invalid SPIR-V instruction length')
        args = words[offset + 1:offset + count]
        if 19 <= opcode <= 33:
            types[args[0]] = (opcode, args[1:])
        elif opcode == 71:  # OpDecorate
            decorations[args[0]][args[1]] = args[2:]
        elif opcode == 59:  # OpVariable
            variables.append(args[:3])
        offset += count

    def shape(type_id):
        opcode, args = types[type_id]
        if opcode == 23:  # OpTypeVector
            return shape(args[0]) * args[1]
        if opcode == 22 and args == (32,):  # OpTypeFloat
            return 'f'
        if opcode == 21 and args == (32, 0):  # OpTypeInt
            return 'u'
        raise ValueError(f'Unsupported interface type {opcode} {args}')

    inputs, outputs, bindings = {}, {}, {}
    for pointer, variable, storage in variables:
        dec = decorations[variable]
        if 30 in dec and storage in (1, 3):  # Location, Input/Output
            interface = inputs if storage == 1 else outputs
            interface[dec[30][0]] = (shape(types[pointer][1][1]), 13 in dec, 14 in dec)
        if 34 not in dec:
            continue
        target = types[pointer][1][1]
        opcode, args = types[target]
        if storage == 12 or storage == 2 and 3 in decorations[target]:
            kind = 'storage_buffer'
        elif storage == 2 and opcode == 30:
            kind = 'uniform_buffer'
        elif storage == 0 and opcode == 26:
            kind = 'sampler'
        elif storage == 0 and opcode == 25 and args[5] == 1:
            kind = 'sampled_image'
        else:
            raise ValueError(f'Unsupported descriptor type {storage} {opcode} {args}')
        bindings[(dec[34][0], dec[33][0])] = kind
    return inputs, outputs, bindings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('pack', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    sources = defaultdict(lambda: defaultdict(set))
    for record in sorted((args.pack / 'records').glob('*.djkspv')):
        data = record.read_bytes()
        if data[:8] != b'DJKREF01':
            raise ValueError(f'Invalid packed record {record}')
        key_len = struct.unpack_from('<Q', data, 80)[0]
        fields = data[96:96 + key_len].decode().split('|', 7)
        if len(fields) != 8 or fields[0] != 'stage-v3':
            continue
        entry = re.search(r'entry_point: "(vs_main|fs_main)"', fields[5])
        if entry and '("ENABLE_PBR", 4607182418800017408)' in fields[6]:
            sources[fields[4]][entry[1]].add(data[8:72].decode())
    source, entries = max(sources.items(), key=lambda item: len(item[1]['fs_main']))
    if len(entries['vs_main']) < 2 or len(entries['fs_main']) < 6:
        raise ValueError('Capture lacks two vertex and six fragment variants from the same BSP source')
    selected = [('vs_main', h) for h in sorted(entries['vs_main'])[:2]]
    selected.extend(('fs_main', h) for h in sorted(entries['fs_main'])[:6])

    vertices, fragments, bindings, rows = [], [], {}, []
    for entry, digest in selected:
        path = (args.pack / 'blobs' / (digest + '.spv')).resolve()
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f'Shader hash mismatch in {path}')
        inputs, outputs, descriptors = reflect(data)
        if entry == 'vs_main':
            vertices.append((inputs, outputs))
        else:
            if outputs != {0: ('ffff', False, False)}:
                raise ValueError('Expected a single vec4 fragment color')
            fragments.append(inputs)
        for binding, kind in descriptors.items():
            if binding in bindings and bindings[binding] != kind:
                raise ValueError(f'Incompatible descriptor at {binding}')
            bindings[binding] = kind
        rows.append(f'{entry}\t{path.as_posix()}')

    vertex_inputs = vertices[0][0]
    for inputs, outputs in vertices:
        if inputs != vertex_inputs or any(outputs != fragment for fragment in fragments):
            raise ValueError('Incompatible vertex and fragment interfaces')
    rows.extend(f'binding\t{group}\t{slot}\t{kind}' for (group, slot), kind in sorted(bindings.items()))
    rows.extend(f'attribute\t{loc}\t{shape[0]}' for loc, shape in sorted(vertex_inputs.items()))
    with args.output.open('x', encoding='utf-8') as manifest:
        manifest.write('\n'.join(rows) + '\n')
    print(f'BSP source {source}, {len(vertices)} vertex x {len(fragments)} fragment shaders')


if __name__ == '__main__':
    main()
