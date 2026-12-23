#!/usr/bin/env python3
"""Offline compile/inspect source candidates only. Never enables a backend.

Reuse only exactly equal invocations in the same run, and only after successful
compilation, reflection, validation and disassembly. Each manifest ID remains
in the report, with a reference to the canonical invocation's evidence.
"""
import argparse
import hashlib
import json
import pathlib
import subprocess
import sys


def run(cmd, log):
    try:
        result = subprocess.run([str(x) for x in cmd], capture_output=True, text=True, errors='replace')
        log.write_text(result.stdout + result.stderr, encoding='utf-8')
        return result.returncode
    except OSError as exc:
        log.write_text(str(exc), encoding='utf-8')
        return 127


def requests(manifest, match='', include_candidates=False, target='both'):
    for entry in manifest['entries']:
        if ((entry['status'] != 'ported' and not include_candidates)
                or not entry.get('slang_source') or match not in entry['id']):
            continue
        for backend in ('spirv', 'dxil'):
            if target in (backend, 'both'):
                yield entry, backend


def invocation_key(entry, target):
    # Keep the source filename, entry, stage and complete ordered compiler
    # arguments. Never equate different files, even if their text matches:
    # relative includes, source-location macros and reflection can differ.
    return (entry['slang_source'], entry['slang_entry'], entry['stage'], target,
            tuple(entry['targets'][target]['arguments']))


def succeeded(record):
    return (record['compile_returncode'] == 0 and record.get('validator_returncode') == 0
            and record.get('disassembly_returncode') == 0 and bool(record.get('reflection')))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--slangc'); p.add_argument('--expected-version')
    p.add_argument('--spirv-val'); p.add_argument('--spirv-dis')
    p.add_argument('--dxc'); p.add_argument('--dxv', help='DXIL validator executable; required to mark validator pass')
    p.add_argument('--out', type=pathlib.Path)
    p.add_argument('--match', default='', help='substring of stable entry ID')
    p.add_argument('--include-candidates', action='store_true', help='Attempt pending entries with a translated source; never implies ready')
    p.add_argument('--target', choices=['spirv', 'dxil', 'both'], default='both')
    p.add_argument('--no-reuse', action='store_true', help='Compile every manifest request independently (A/B)')
    p.add_argument('--plan', action='store_true', help='Count exact invocation groups without calling a compiler')
    a = p.parse_args()
    root = pathlib.Path(__file__).resolve().parent
    manifest = json.loads((root / 'port.json').read_text(encoding='utf-8'))
    planned = list(requests(manifest, a.match, a.include_candidates, a.target))
    unique = len({invocation_key(e, t) for e, t in planned})
    print(f'{len(planned)} manifest target requests; {unique} distinct exact invocations; '
          f'{len(planned)-unique} potential same-run reuses')
    if a.plan:
        return 0
    # Preserve the original toolchain requirements for actual compilation.
    for name in ('slangc', 'expected_version', 'spirv_val', 'spirv_dis', 'dxc', 'out'):
        if not getattr(a, name):
            p.error(f'--{name.replace("_", "-")} is required unless --plan is used')
    a.out = a.out.resolve()
    a.out.mkdir(parents=True, exist_ok=True)
    version_log = a.out / 'slang-version.txt'
    if run([a.slangc, '-version'], version_log) or a.expected_version not in version_log.read_text(encoding='utf-8'):
        sys.exit('Workspace compiler pin mismatch; see slang-version.txt')
    version = version_log.read_text(encoding='utf-8').strip()
    results = []
    successful = {}
    attempts = 0
    for entry, target in planned:
        key = invocation_key(entry, target)
        if not a.no_reuse and key in successful:
            canonical = successful[key]
            # A shared artifact is not a separate compilation, and its entry
            # still needs its own host ABI review. Keep the actual command.
            results.append(dict(canonical, id=entry['id'], reused_from=canonical['id']))
            continue
        stem = (entry['slang_source'].removesuffix('.slang') + '_' + entry['slang_entry']
                + '_' + hashlib.sha256(entry['id'].encode()).hexdigest()[:8])
        directory = a.out / target / stem
        directory.mkdir(parents=True, exist_ok=True)
        binary = directory / ('shader.spv' if target == 'spirv' else 'shader.dxil')
        reflection = directory / 'reflection.json'
        for file in (binary, reflection, directory / 'validate.log', directory / 'disassembly.txt'):
            file.unlink(missing_ok=True)
        args = [str(reflection) if x == '<entry>.reflection.json' else x for x in key[-1]]
        cmd = [a.slangc, root / entry['slang_source'], *args, '-o', binary]
        record = {'id': entry['id'], 'target': target, 'compiler_version': version,
                  'command': [str(x) for x in cmd], 'backend_ready': False,
                  'artifact_dir': str(directory), 'reused_from': None}
        attempts += 1
        rc = run(cmd, directory / 'compile.log')
        record['compile_returncode'] = rc
        if rc == 0 and binary.is_file():
            record.update(bytes=binary.stat().st_size, sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                          reflection=str(reflection) if reflection.is_file() else None)
            if target == 'spirv':
                record['validator_returncode'] = run([a.spirv_val, '--target-env', 'vulkan1.1', binary], directory / 'validate.log')
                record['disassembly_returncode'] = run([a.spirv_dis, binary], directory / 'disassembly.txt')
            else:
                record['disassembly_returncode'] = run([a.dxc, '-dumpbin', binary], directory / 'disassembly.txt')
                record['validator_returncode'] = run([a.dxv, binary], directory / 'validate.log') if a.dxv else None
            record['abi_review'] = 'manual comparison required; never auto-enable'
        results.append(record)
        if succeeded(record):
            successful[key] = record
    (a.out / 'report.json').write_text(json.dumps(results, indent=2) + '\n', encoding='utf-8')
    print(f'{len(results)} target records; {attempts} compiler invocations; '
          f'{len(results)-attempts} reused; review report.json; no pipeline enabled')
    return 1 if not results or any(not succeeded(r) for r in results) else 0


if __name__ == '__main__':
    sys.exit(main())
