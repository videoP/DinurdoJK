#!/usr/bin/env python3
"""Generate a Slang source port of one captured real BSP fragment, then gate its ABI.
No game/compiler integration or cache mutations; outputs stay inside the fixture.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import time


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args):
    args = [str(x) for x in args]
    print('+', subprocess.list2cmdline(args), flush=True)
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE).stdout


def literal(words):
    for i, w in enumerate(words):
        if 0 in w.to_bytes(4, 'little'):
            return (b''.join(x.to_bytes(4, 'little') for x in words[:i+1])
                    .split(b'\0', 1)[0].decode(), i+1)
    raise ValueError('unterminated SPIR-V string')


def interface(path, entry):
    """Conservative flat stage ABI gate, independent of variable IDs/names."""
    data = path.read_bytes()
    if len(data) < 20 or len(data) % 4:
        raise ValueError('invalid SPIR-V size')
    words = struct.unpack('<' + 'I'*(len(data)//4), data)
    if words[0] != 0x07230203:
        raise ValueError('invalid SPIR-V magic')
    types, variables, decorations = {}, {}, {}
    entries, modes, capabilities, extensions = [], [], set(), set()
    i = 5
    while i < len(words):
        n, op = words[i] >> 16, words[i] & 65535
        if not n or i+n > len(words):
            raise ValueError('bad SPIR-V instruction')
        a = words[i+1:i+n]
        if op == 15:  # OpEntryPoint
            name, consumed = literal(a[2:])
            entries.append((a[0], a[1], name, a[2+consumed:]))
        elif op in (16, 331):  # ExecutionMode / ExecutionModeId
            modes.append((op, a))
        elif op == 17:
            capabilities.add(a[0])
        elif op == 10:
            extensions.add(literal(a)[0])
        elif op in (20, 21, 22, 23, 24, 28, 29, 30, 32):
            types[a[0]] = (op, a[1:])
        elif op == 59:  # OpVariable
            variables[a[1]] = (a[0], a[2])
        elif op == 71:  # OpDecorate
            decorations.setdefault(a[0], []).append(a[1:])
        elif op in (73, 74, 75, 332):
            raise ValueError('grouped or ID decorations not supported by probe')
        i += n
    if len(entries) != 1 or entries[0][0] != 4 or entries[0][2] != entry:
        raise ValueError(f'expected single Fragment entry {entry}, got {entries}')
    _, func, _, ids = entries[0]

    def shape(type_id):
        op, a = types[type_id]
        if op in (20, 21, 22):  # bool/int/float
            return (op, a)
        if op in (23, 24):  # vector/matrix
            return (op, shape(a[0]), a[1])
        # Native world varyings are flat scalar/vector variables. Do not
        # guess how to compare unfamiliar interface structs or arrays.
        raise ValueError(f'unsupported stage interface type opcode {op}')

    signature = []
    for var in ids:
        ptr, storage = variables[var]
        if storage not in (1, 3):  # Input/Output (SPIR-V 1.4 may list resources)
            continue
        op, a = types[ptr]
        if op != 32 or a[0] != storage:
            raise ValueError('unexpected interface pointer')
        dec = decorations.get(var, [])
        # Include location, component, index, built-in, interpolation,
        # invariant and per-sample flags. RelaxedPrecision is also relevant
        # to this precision/performance comparison.
        relevant = sorted(d for d in dec if d[0] in (0, 11, 13, 14, 15, 16, 17, 18, 30, 31, 32))
        if not any(d[0] in (11, 30) for d in relevant):
            raise ValueError('stage IO missing explicit location or built-in')
        signature.append((storage, tuple(relevant), shape(a[1])))
    execution = []
    for op, a in modes:
        if a[0] != func or op != 16:
            raise ValueError('unsupported execution mode ID')
        execution.append(a[1:])
    return sorted(signature), sorted(execution), capabilities, extensions


def instruction_count(path):
    data = path.read_bytes()
    offset, count = 20, 0
    while offset < len(data):
        words = struct.unpack_from('<I', data, offset)[0] >> 16
        offset += words * 4
        count += 1
    return count


def resource_abi(reflection):
    """Compare descriptor type, count, access and recursive buffer layouts.
    Ignore source names and SPIR-V IDs; refuse unfamiliar resource categories.
    """
    types = reflection.get('types', {})

    def fields(obj):
        return {k: v for k, v in obj.items() if k not in ('name', 'type', 'members', 'id')}

    def ty(type_id):
        if type_id not in types:
            if type_id.startswith('_'):
                raise ValueError(f'unresolved reflected type {type_id}')
            return type_id
        obj = types[type_id]
        return {'properties': fields(obj), 'members': [
            {'properties': fields(m), 'type': ty(m['type'])}
            for m in obj.get('members', [])]}

    kinds = ('ubos', 'ssbos', 'separate_images', 'separate_samplers', 'textures',
             'images', 'subpass_inputs', 'acceleration_structures', 'push_constants',
             'atomic_counters', 'storage_images')
    known = set(kinds) | {'types', 'entryPoints', 'inputs', 'outputs', 'specialization_constants'}
    if set(reflection) - known:
        raise ValueError(f'unrecognized reflection categories: {set(reflection)-known}')
    if reflection.get('specialization_constants'):
        raise ValueError('probe expects fully baked specialization constants')
    result = {}
    for kind in kinds:
        for obj in reflection.get(kind, []):
            if kind in ('push_constants', 'atomic_counters', 'acceleration_structures', 'subpass_inputs', 'images', 'storage_images'):
                raise ValueError(f'unsupported resource category {kind}')
            key = f"{obj['set']}:{obj['binding']}"
            if key in result:
                raise ValueError(f'duplicate binding {key}')
            result[key] = {'kind': kind, 'properties': fields(obj), 'type': ty(obj['type'])}
    return result


def annotations(source):
    # SPIRV-Cross SM 5.1+ maps Vulkan set to register space and binding to
    # register number. Make that contract explicit instead of relying on
    # Slang's automatic HLSL register-class shifts. Stage ABI is checked below.
    result = []
    for line in source.splitlines():
        reg = re.search(r':\s*register\(\s*[btsu](\d+)\s*(?:,\s*space(\d+))?\s*\)', line)
        if reg:
            line = f'[[vk::binding({reg[1]}, {reg[2] or 0})]] ' + line
        loc = re.search(r':\s*(?:TEXCOORD|SV_Target)(\d+)\s*;', line, re.I)
        if loc:
            line = f'[[vk::location({loc[1]})]] ' + line
        result.append(line)
    return '\n'.join(result) + '\n'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('fixture', type=Path, help='absolute probe directory / full baseline SHA256')
    p.add_argument('--cross', default='spirv-cross')
    p.add_argument('--slangc', default='slangc')
    p.add_argument('--val', default='spirv-val')
    p.add_argument('--opt', default='spirv-opt')
    p.add_argument('--optimization', choices=('0', '1', '2', '3'), default='2')
    p.add_argument('--from-optimized', action='store_true', help='cross-translate optimized baseline instead of pre-opt Naga')
    p.add_argument('--reuse-source', action='store_true', help='compile manually reviewed/edited port.slang without regenerating')
    p.add_argument('--no-spirv-opt', action='store_true', help='separate unoptimized postprocess comparison')
    p.add_argument('--diagnose-baseline', action='store_true',
                   help='continue offline diagnostics after an invalid baseline; forbid replay approval')
    a = p.parse_args()
    root = a.fixture.resolve()
    baseline, raw = root/'baseline.spv', root/'naga_raw.spv'
    candidate, source = root/'candidate.spv', root/'port.slang'
    receipt = root/'approved.txt'
    receipt.unlink(missing_ok=True)
    sha = digest(baseline)
    if sha != root.name.lower():
        raise ValueError('fixture directory must be the exact baseline SHA256')
    entry = (root/'entry.txt').read_text().strip()
    if not re.fullmatch(r'[A-Za-z_]\w*', entry, re.ASCII):
        raise ValueError(f'invalid entry {entry!r}')
    spirv_version = struct.unpack_from('<I', baseline.read_bytes(), 4)[0]
    target_env, profile = (('vulkan1.3', 'spirv_1_6') if spirv_version >= 0x10600 else
                           ('vulkan1.2', 'spirv_1_5') if spirv_version >= 0x10400 else
                           ('vulkan1.1', 'spirv_1_3'))
    baseline_valid = True
    inputs = (baseline,) if baseline.read_bytes() == raw.read_bytes() else (baseline, raw)
    for f in inputs:
        try:
            run([a.val, '--target-env', target_env, f])
        except subprocess.CalledProcessError:
            if not a.diagnose_baseline:
                raise
            baseline_valid = False
            print(f'Invalid captured input {f.name}; collecting offline diagnostics only.', file=sys.stderr)
    if not a.reuse_source:
        translated = run([a.cross, baseline if a.from_optimized else raw,
                          '--hlsl', '--shader-model', '60', '--entry', entry,
                          '--stage', 'frag'])
        (root/'cross_original.hlsl').write_text(translated, encoding='utf-8')
        if entry != 'main':
            translated, count = re.subn(r'(?m)^(\w+\s+)main(?=\s*\()', rf'\g<1>{entry}', translated)
            if count != 1:
                raise ValueError('expected one SPIRV-Cross HLSL entry named main')
        source.write_text(annotations(translated), encoding='utf-8')
    version = subprocess.check_output([a.slangc, '-version'], stderr=subprocess.STDOUT, text=True).strip()
    start = time.perf_counter()
    intermediate = root/'slang_raw.spv'
    cmd = [a.slangc, source, '-entry', entry, '-stage', 'fragment', '-target', 'spirv',
           '-profile', profile, '-emit-spirv-directly', '-fvk-use-entrypoint-name',
           '-fvk-use-dx-layout', '-fvk-use-dx-position-w', f'-O{a.optimization}', '-o', intermediate]
    run(cmd)
    slang_ms = 1000*(time.perf_counter()-start)
    run([a.val, '--target-env', target_env, intermediate])
    start = time.perf_counter()
    if a.no_spirv_opt:
        candidate.write_bytes(intermediate.read_bytes())
    else:
        run([a.opt, f'--target-env={target_env}', '-O', '--preserve-bindings', intermediate, '-o', candidate])
    opt_ms = 1000*(time.perf_counter()-start)
    run([a.val, '--target-env', target_env, candidate])
    b, c = interface(baseline, entry), interface(candidate, entry)
    reflected = []
    for f in (baseline, candidate):
        r = json.loads(run([a.cross, f, '--reflect']))
        (root/(f.stem+'.reflect.json')).write_text(json.dumps(r, indent=2), encoding='utf-8')
        reflected.append(resource_abi(r))
    checks = {'baseline_validation': baseline_valid, 'stage_io': b[0] == c[0], 'execution_modes': b[1] == c[1],
              'no_new_capabilities': c[2] <= b[2], 'no_new_extensions': c[3] <= b[3],
              'descriptor_abi': reflected[0] == reflected[1], 'different_words': sha != digest(candidate)}
    report = {'entry': entry, 'target_env': target_env, 'baseline': sha, 'candidate': digest(candidate),
              'baseline_bytes': baseline.stat().st_size, 'candidate_bytes': candidate.stat().st_size,
              'naga_raw_bytes': raw.stat().st_size, 'slang_raw_bytes': intermediate.stat().st_size,
              'slang_version': version, 'slang_ms': slang_ms, 'postprocess_ms': opt_ms,
              'slang_command': [str(x) for x in cmd], 'from_optimized': a.from_optimized,
              'reused_source': a.reuse_source, 'source_sha256': digest(source), 'checks': checks,
              'baseline_instruction_count': instruction_count(baseline),
              'candidate_instruction_count': instruction_count(candidate),
              'added_capabilities': sorted(c[2] - b[2]), 'added_extensions': sorted(c[3] - b[3]),
              'baseline_io': b[0], 'candidate_io': c[0], 'baseline_resources': reflected[0],
              'candidate_resources': reflected[1]}
    (root/'report.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
    if not all(checks.values()):
        raise ValueError(f'ABI gate failed: {checks}. Inspect report.json; no approval written.')
    receipt.write_text(f'DJK_SLANG_ABI_V1\n{sha}\n{digest(candidate)}\n{entry}\n', encoding='ascii')
    print('Approved for experimental replay (ABI only, not visual equivalence).', flush=True)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        print(f'Probe failed: {exc}', file=sys.stderr)
        sys.exit(1)
