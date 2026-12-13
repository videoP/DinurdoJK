"""Offline replay only; never modifies the existing shader cache or game build."""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from shared_sources import read_source
import subprocess
import struct
import time
from template_paths import slang

HERE = Path(__file__).resolve().parent
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--slangc', help="Explicit path to the developer SDK compiler")
p.add_argument('--spirv-val')
p.add_argument('--spirv-dis')
p.add_argument('--dxc')
p.add_argument('--dxv', help='DXIL validator executable accepting a binary path')
p.add_argument('--target', choices=['spirv', 'dxil', 'both'], default='both')
p.add_argument('--entry', action='append', help='Exact stable ID; repeat to select several')
p.add_argument('--composition', choices=['private','public'], default='private')
p.add_argument('--encoded', action='store_true', help='Select existing ocean-trimmed encoded enhanced fragment route; require explicit enhanced fragment entry')
p.add_argument('--recipe-file', type=Path, help='Exact generated recipe shape JSON, not a runtime shader translation')
defines = p.add_mutually_exclusive_group()
defines.add_argument('--defines-json', type=Path, help='Exact effective Rust compilation constants, JSON object or array of pairs')
defines.add_argument('--capture-record', type=Path, help='WP08 capture record with exact constants_bits for one BSP stage')
p.add_argument('--dry-run', action='store_true', help='Print commands without invoking compiler')
p.add_argument('--out', default=str(HERE / 'offline-results'))
a = p.parse_args()
if not a.slangc and not a.dry_run:
    p.error('supply the workspace-pinned --slangc')
if os.name == 'nt' and not a.dry_run:
    # Child processes inherit the error mode. Log compiler crashes without a
    # Windows application error dialog blocking the replay.
    import ctypes
    kernel32 = ctypes.WinDLL('kernel32')
    kernel32.SetErrorMode(kernel32.GetErrorMode() | 0x0002)  # SEM_NOGPFAULTERRORBOX
manifest = json.loads((HERE / 'port.json').read_text())
entries = [e for e in manifest['entries'] if e['status'] == 'ported' and (not a.entry or e['id'] in a.entry)]
if a.entry and set(a.entry) != {e['id'] for e in entries}:
    p.error('entry missing or not source-ported')
out = Path(a.out).resolve()
out.mkdir(parents=True, exist_ok=True)

def run(args, path):
    start = time.perf_counter()
    try:
        r = subprocess.run(args, cwd=HERE, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, errors='replace', timeout=120)
        path.write_text(r.stdout, encoding='utf-8')
        return {'args': list(map(str, args)), 'returncode': r.returncode, 'elapsed_ms': round((time.perf_counter() - start)*1000, 2), 'log': str(path)}
    except subprocess.TimeoutExpired as e:
        captured = (e.stdout or b'').decode('utf-8', errors='replace')
        path.write_text(f'{captured}\n{e}\n', encoding='utf-8')
        return {'args': list(map(str, args)), 'returncode': None, 'log': str(path), 'timed_out': True}
    except OSError as e:
        path.write_text(str(e), encoding='utf-8')
        return {'args': list(map(str, args)), 'returncode': None, 'log': str(path)}

if a.encoded and (not a.entry or any(not e.get('encoded_source') for e in entries)):
    p.error('--encoded requires explicit enhanced fragment entries')
if a.recipe_file and (not a.entry or any(not e.get('recipe_generator') for e in entries)):
    p.error('--recipe-file requires explicit generated entries')
if a.recipe_file and not (a.defines_json or a.capture_record):
    p.error('--recipe-file requires matching effective constants')
actual_defines = dict(json.loads(a.defines_json.read_text())) if a.defines_json else None
if a.capture_record:
    if len(entries) != 1 or not a.entry:
        p.error('--capture-record requires one explicit --entry')
    capture = dict(line.split('=', 1) for line in a.capture_record.read_text(encoding='utf-8').splitlines() if '=' in line)
    entry = entries[0]
    if capture.get('entry') != entry['original_entry'] or capture.get('stage', '').lower() != entry['stage']:
        p.error('capture entry/stage does not match the selected BSP route')
    try:
        actual_defines = {
            key: struct.unpack('<d', struct.pack('<Q', bits))[0]
            for key, bits in ast.literal_eval(capture['constants_bits'])
        }
    except (KeyError, ValueError, SyntaxError, struct.error, TypeError) as error:
        p.error(f'invalid constants_bits: {error}')
version = None if a.dry_run else run([a.slangc, '-version'], out/'slangc-version.txt')
results = []
for e in entries:
    for target in ('spirv','dxil') if a.target == 'both' else (a.target,):
        base = out / (e['id']+'.'+target)
        binary = Path(str(base)+('.spv' if target == 'spirv' else '.dxil'))
        reflection = Path(str(base)+'.reflection.json')
        if not a.dry_run:
            binary.unlink(missing_ok=True)
            reflection.unlink(missing_ok=True)
        source = e['slang_source']
        if a.encoded: source = e['encoded_source'] if a.composition=='private' else e['encoded_public_source']
        elif a.composition=='public': source = e.get('public_slang_source', source)
        source_path = slang(source)
        if a.recipe_file:
            from generate_recipe import generate
            recipe = json.loads(a.recipe_file.read_text())
            expected = 'GeneratedBasic' if '.generated_basic.' in e['id'] else 'GeneratedEnhanced'
            if recipe['material']['program'] != expected: p.error('recipe program does not match entry')
            data, meta = generate(read_source(slang(f'full_lean_{a.composition}.slang')), recipe)
            source_path = out/(e['id']+'.generated.slang')
            source_path.write_text(data)
            (out/(e['id']+'.recipe.json')).write_text(json.dumps(meta, indent=2)+'\n')
        else:
            # Live templates are authoring sources; stage the same expanded
            # text as the host before handing a path to native slangc.
            expanded_path = out/(e['id']+'.'+target+'.expanded.slang')
            expanded_path.write_text(read_source(source_path), encoding='utf-8')
            source_path = expanded_path
        template = list(e['targets'][target]['arguments'])
        if actual_defines is not None:
            # Remove smoke definitions; use only exact captured constants. Defaults
            # retain original meaning for overrides not supplied by the Rust route.
            filtered=[]; i=0
            while i<len(template):
                if template[i]=='-D': i+=2
                else: filtered.append(template[i]);i+=1
            template=filtered
            for k,v in actual_defines.items():
                if k.startswith('DJK_'): k=k[4:]
                default=e['example_defines'].get(k)
                if default in ('true','false') or isinstance(v,bool):
                    if v not in (0,1,False,True,'true','false','0','1'): p.error(f'invalid bool {k}')
                    v='true' if v in (1,True,'true','1') else 'false'
                elif isinstance(default,str) and default.endswith('u'): v=str(int(v))+'u'
                else: v=str(v)
                template.extend(['-D',f'DJK_{k}={v}'])
        args = [str(source_path) if x == e['slang_source'] else str(reflection) if x == '<reflection.json>' else str(binary) if x.startswith('<output.') else x for x in template]
        args.extend(['-I', str(HERE)])
        if a.dry_run:
            print(json.dumps([a.slangc or '<pinned slangc>', *args]));continue
        result = {'id': e['id'], 'target': target, 'compile': run([a.slangc, *args], Path(str(base)+'.compile.log')), 'validation': 'not run', 'interface_review': 'pending'}
        if result['compile']['returncode'] == 0 and binary.is_file():
            result.update(bytes=binary.stat().st_size, sha256=hashlib.sha256(binary.read_bytes()).hexdigest(), reflection=str(reflection) if reflection.exists() else None)
            validator = a.spirv_val if target=='spirv' else a.dxv
            if validator:
                cmd = [validator, '--target-env', 'vulkan1.1', str(binary)] if target=='spirv' else [validator, str(binary)]
                result['validator'] = run(cmd, Path(str(base)+'.validation.log'))
                result['validation'] = 'pass' if result['validator']['returncode']==0 else 'fail'
            if target=='spirv' and a.spirv_dis:
                result['disassembly'] = run([a.spirv_dis, str(binary)], Path(str(base)+'.dis.txt'))
            if target=='dxil' and a.dxc:
                result['dumpbin'] = run([a.dxc,'-dumpbin',str(binary)], Path(str(base)+'.dump.txt'))
        else:
            result['validation'] = 'compile failed'
        results.append(result)
        print(e['id'], target, result['validation'])
        (out/'results.json').write_text(json.dumps({'compiler': version, 'entries':results}, indent=2)+'\n')
raise SystemExit(1 if any(r['compile']['returncode'] != 0 or r['validation'] in ('fail','compile failed') for r in results) else 0)
