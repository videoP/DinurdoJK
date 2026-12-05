#!/usr/bin/env python3
"""Proof-of-concept: extract an actual resource-free SPIR-V function as a library.
Use the same canonical library across captures; link offline, validate, replay in HAL.
Only the narrow audited scalar/vector BRDF ABI is accepted. No external shader inputs.
"""
import argparse
import hashlib
import pathlib
import re
import struct
import subprocess
import tempfile
import time

ID = re.compile(r'%\d+\b')
DEF = re.compile(r'^(%\d+)\s*=\s*(Op\w+)\b')
NAME = re.compile(r'^OpName\s+(%\d+)\s+"([^"\\]+)"$')
ALLOWED = {'fresnel_schlick', 'distribution_ggx', 'geometry_schlick_ggx', 'smith_ggx_visibility'}
# No pointers, loads, calls, conditional branches, barriers, memory side effects, globals, or overrides.
# A single unconditional Naga prelude branch is permitted.
PURE = set('''OpFunction OpFunctionParameter OpLabel OpBranch OpFunctionEnd OpReturnValue
OpFAdd OpFSub OpFMul OpFDiv OpFNegate OpVectorTimesScalar OpDot OpExtInst
OpCompositeConstruct OpCompositeExtract OpVectorShuffle OpCopyObject'''.split())
TYPES = {'OpTypeFloat', 'OpTypeVector', 'OpTypeFunction', 'OpConstant', 'OpConstantComposite', 'OpConstantNull', 'OpExtInstImport'}
# All are resource-independent GLSL.std.450 float operations used by the BRDFs.
EXT = {'FClamp', 'NClamp', 'FMax', 'NMax', 'FMin', 'NMin', 'FAbs'}


def op(line):
    m = DEF.match(line)
    return m[2] if m else line.split()[0]


def defined(line):
    m = DEF.match(line)
    return m[1] if m else None


def refs(line):
    return ID.findall(line.split('=', 1)[1] if defined(line) else line)


def command(tool, *args):
    start = time.perf_counter()
    subprocess.run([tool, *map(str, args)], check=True)
    print(f'  {tool}: {(time.perf_counter()-start)*1000:.2f} ms')


def read_assembly(path):
    output = subprocess.check_output(['spirv-dis', '--raw-id', '--no-header', str(path)], text=True)
    # Ignore blank/comment lines. Naga names in the supported shader functions are ASCII.
    return [line.strip() for line in output.splitlines() if line.strip() and not line.lstrip().startswith(';')]


def version(path):
    with path.open('rb') as f:
        magic, v = struct.unpack('<II', f.read(8))
    if magic != 0x07230203 or v >> 16 != 1 or (v >> 8 & 255) > 6:
        raise ValueError('Unsupported SPIR-V header')
    return f'spv1.{v >> 8 & 255}'


def parse(lines):
    first = next(i for i, line in enumerate(lines) if op(line) == 'OpFunction')
    globals_ = lines[:first]
    functions = []
    start = first
    for i in range(first, len(lines)):
        if op(lines[i]) == 'OpFunctionEnd':
            functions.append(lines[start:i+1])
            start = i+1
    if start != len(lines) or any(op(fn[0]) != 'OpFunction' for fn in functions):
        raise ValueError('Unexpected function layout')
    return globals_, functions


def linkage(globals_, decorations):
    # SPIR-V logical layout: capabilities before extensions, annotations before types.
    if any('Linkage' in line for line in globals_ if op(line) in {'OpCapability', 'OpDecorate'}):
        raise ValueError('Already-linkable input is unsupported')
    cap = next(i for i, l in enumerate(globals_) if op(l) != 'OpCapability')
    globals_ = globals_[:cap] + ['OpCapability Linkage'] + globals_[cap:]
    type_at = next(i for i, l in enumerate(globals_) if op(l).startswith('OpType'))
    return globals_[:type_at] + decorations + globals_[type_at:]


def canonical(lines):
    mapping = {}
    def rename(m):
        return mapping.setdefault(m[0], f'%{len(mapping)+1}')
    return '\n'.join(ID.sub(rename, l) for l in lines) + '\n'


def extract(lines, symbol):
    globals_, functions = parse(lines)
    names = [NAME.fullmatch(l) for l in globals_]
    ids = [m[1] for m in names if m and m[2] == symbol]
    if len(ids) != 1:
        raise ValueError(f'{symbol}: expected one OpName, found {len(ids)} (is it reachable?)')
    fid = ids[0]
    function = next((f for f in functions if defined(f[0]) == fid), None)
    if function is None:
        raise ValueError('Named function not found')
    if any(fid in refs(l) for l in globals_ if op(l) == 'OpEntryPoint'):
        raise ValueError('Cannot extract entry point')
    if not any(op(l) == 'OpFunctionCall' and fid in refs(l) for f in functions if f is not function for l in f):
        raise ValueError('No consumer call to selected function')
    if [l for l in globals_ if op(l) == 'OpMemoryModel'] != ['OpMemoryModel Logical GLSL450']:
        raise ValueError('Only Logical GLSL450 supported in phase 1')
    body = [l for l in function if op(l) not in {'OpLine', 'OpNoLine'}]
    labels = [defined(l) for l in body if op(l) == 'OpLabel']
    branches = [l for l in body if op(l) == 'OpBranch']
    if not (len(labels) == 1 and not branches or
            len(labels) == 2 and branches == [f'OpBranch {labels[1]}']):
        raise ValueError('Only linear math functions (including the Naga prelude) are supported')
    local_ids = {defined(l) for l in body if defined(l)}
    globals_by_id = {defined(l): l for l in globals_ if defined(l)}
    closure = {}
    def visit(identifier):
        if identifier in local_ids or identifier in closure:
            return
        line = globals_by_id.get(identifier)
        if line is None or op(line) not in TYPES:
            raise ValueError(f'Unsupported dependency: {identifier} {line}')
        if op(line) == 'OpTypeFloat' and not line.endswith(' 32'):
            raise ValueError('Only float32 ABI supported')
        if op(line) == 'OpExtInstImport' and not line.endswith('"GLSL.std.450"'):
            raise ValueError('Unsupported extended instruction set')
        for dep in refs(line):
            visit(dep)
        closure[identifier] = line
    for line in body:
        if op(line) not in PURE:
            raise ValueError(f'Unsupported function instruction: {line}')
        if op(line) == 'OpExtInst':
            operands = line.split('=', 1)[1].split()
            if len(operands) < 4 or operands[3] not in EXT:
                raise ValueError(f'Unsupported extended instruction: {line}')
        for identifier in refs(line):
            visit(identifier)
    selected_ids = local_ids | set(closure)
    # Preserve precision and other direct decorations rather than silently changing math.
    annotations = []
    for line in globals_:
        opcode = op(line)
        if not set(refs(line)) & selected_ids:
            continue
        if opcode == 'OpDecorate':
            operands = line.split()
            if operands[2] not in {'RelaxedPrecision', 'NoContraction', 'FPFastMathMode', 'FPRoundingMode'}:
                raise ValueError(f'Unsupported selected decoration: {line}')
            annotations.append(line)
        elif opcode.startswith(('OpGroup', 'OpMemberDecorate', 'OpDecorateId', 'OpDecorateString')):
            raise ValueError(f'Unsupported annotation: {line}')
    # Keep the original ABI and exact operation sequence, independent of consumer IDs.
    export = f'OpDecorate {fid} LinkageAttributes "djk_brdf_v1_{symbol}" Export'
    imports = [l for l in closure.values() if op(l) == 'OpExtInstImport']
    declarations = [l for l in closure.values() if op(l) != 'OpExtInstImport']
    library = canonical(['OpCapability Shader', 'OpCapability Linkage', *imports,
                         'OpMemoryModel Logical GLSL450', *annotations, export, *declarations, *body])
    # An import is an OpFunction + parameters + OpFunctionEnd, before all definitions.
    label = next(i for i, l in enumerate(body) if op(l) == 'OpLabel')
    declaration = body[:label] + ['OpFunctionEnd']
    retained_ids = {defined(l) for l in declaration if defined(l)}
    removed = local_ids - retained_ids
    consumer_globals = []
    for line in globals_:
        if set(refs(line)) & removed:
            if op(line) in {'OpName', 'OpDecorate'}:
                continue
            raise ValueError(f'Unexpected reference to extracted body: {line}')
        consumer_globals.append(line)
    consumer_globals = linkage(consumer_globals, [f'OpDecorate {fid} LinkageAttributes "djk_brdf_v1_{symbol}" Import'])
    consumer = '\n'.join(consumer_globals + declaration + [l for f in functions if f is not function for l in f]) + '\n'
    return library, consumer


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('captures', nargs='+', type=pathlib.Path, help='HAL *.original.spv captures; first is the library donor')
    parser.add_argument('--symbol', choices=sorted(ALLOWED), default='fresnel_schlick')
    parser.add_argument('--vulkan-env', default='vulkan1.3', choices=['vulkan1.0', 'vulkan1.1', 'vulkan1.2', 'vulkan1.3', 'vulkan1.4'])
    parser.add_argument('--inline', action='store_true', help='Also inline entry-point calls after linking (separate A/B)')
    parser.add_argument('--output-dir', type=pathlib.Path, required=True, help='Directory for reusable library and audit files')
    args = parser.parse_args()
    out = args.output_dir
    out.mkdir(parents=True, exist_ok=True)
    library_path = None
    reference = None
    original_version = None
    with tempfile.TemporaryDirectory(prefix='djk-link-') as tmp:
        tmp = pathlib.Path(tmp)
        for capture in args.captures:
            if not capture.name.endswith('.original.spv'):
                raise ValueError('Only explicitly captured *.original.spv inputs are accepted')
            print(f'Processing {capture}')
            env = version(capture)
            command('spirv-val', '--target-env', args.vulkan_env, capture)
            lib_text, consumer_text = extract(read_assembly(capture), args.symbol)
            if reference is None:
                reference, original_version = lib_text, env
                digest = hashlib.sha256((env + '\n' + lib_text).encode()).hexdigest()
                library_path = out / f'{args.symbol}-{digest}.library.spv'
                lib_asm = library_path.with_suffix('.spvasm')
                lib_asm.write_text(lib_text, encoding='utf-8')
                command('spirv-as', '--target-env', env, lib_asm, '-o', library_path)
                command('spirv-val', '--target-env', env, library_path)
            elif lib_text != reference or env != original_version:
                raise ValueError(f'{capture}: independently extracted library does not match donor; refusing reuse')
            stem = capture.name.removesuffix('.original.spv')
            asm = out / f'{stem}.consumer.spvasm'
            asm.write_text(consumer_text, encoding='utf-8')
            consumer = tmp / 'consumer.spv'
            linked = tmp / 'linked.spv'
            command('spirv-as', '--target-env', env, asm, '-o', consumer)
            command('spirv-val', '--target-env', env, consumer)
            command('spirv-link', '--target-env', env, consumer, library_path, '-o', linked)
            if args.inline:
                optimized = tmp / 'inlined.spv'
                command('spirv-opt', '--target-env=' + args.vulkan_env,
                        '--inline-entry-points-exhaustive', '--eliminate-dead-functions',
                        linked, '-o', optimized)
                linked = optimized
            command('spirv-val', '--target-env', args.vulkan_env, linked)
            # Only publish after successful final Vulkan validation. Replay is opt-in.
            final = capture.with_name(stem + '.linked.spv')
            pending = final.with_suffix('.pending')
            pending.write_bytes(linked.read_bytes())
            pending.replace(final)
            print(f'  original={capture.stat().st_size} library={library_path.stat().st_size} '
                  f'consumer={consumer.stat().st_size} linked={final.stat().st_size} bytes')
            print(f'  published {final}')


if __name__ == '__main__':
    main()
