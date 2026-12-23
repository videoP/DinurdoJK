#!/usr/bin/env python3
"""WP05 offline compile driver. Does not alter Cargo caches or activate native shaders."""
import argparse, hashlib, json, pathlib, subprocess, sys

here = pathlib.Path(__file__).resolve().parent
manifest = json.loads((here / 'port.json').read_text())
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--slangc', required=True, help='Path to WP08 pinned slangc')
p.add_argument('--expected-version', required=True, help='Expected substring of slangc -version output')
p.add_argument('--spirv-val', required=True, help='Path to Khronos spirv-val')
p.add_argument('--spirv-dis', help='Optional spirv-dis path for interface inspection')
p.add_argument('--dxv', help='Optional Microsoft DXIL validator executable (not dxc dumpbin)')
p.add_argument('--out', required=True, type=pathlib.Path, help='External output folder, not Cargo target/cache')
p.add_argument('--match', default='', help='Only entry IDs containing this substring')
p.add_argument('--target', choices=['both','spirv','dxil'], default='both')
p.add_argument('--vulkan-env', default='vulkan1.1')
p.add_argument('--define', action='append', default=[], metavar='NAME=VALUE', help='Replace a compile-time macro for selected entries; use --match and a fresh output directory')
a = p.parse_args()
key_overrides = {}
for item in a.define:
    name, sep, value = item.partition('=')
    if not sep or not name or not value: p.error('--define requires NAME=VALUE')
    key_overrides[name] = value
if key_overrides and not a.match: p.error('--define requires --match')
selected = [e for e in manifest['entries'] if e['status']=='ported' and a.match in e['id']]
for e in selected:
    if not key_overrides.keys() <= e.get('defines', {}).keys(): p.error('Unknown override for '+e['id'])

def execute(args, logfile):
    try:
        run = subprocess.run([str(x) for x in args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace')
        logfile.write_text(run.stdout, encoding='utf-8')
        return run.returncode
    except OSError as ex:
        logfile.write_text(str(ex), encoding='utf-8')
        return 127

a.out = a.out.resolve(); a.out.mkdir(parents=True, exist_ok=True)
if execute([a.slangc,'-version'], a.out/'compiler-version.txt'):
    sys.exit('Could not query Slang version.')
version=(a.out/'compiler-version.txt').read_text(encoding='utf-8').strip()
if a.expected_version not in version:
    sys.exit('Version mismatch; use the pinned toolchain selected by WP08.')
results=[]
for entry in manifest['entries']:
    if entry['status'] != 'ported' or a.match not in entry['id']: continue
    for target in ('spirv','dxil') if a.target=='both' else (a.target,):
        folder=a.out / entry['id'] / target; folder.mkdir(parents=True,exist_ok=True)
        binary=folder/('shader.spv' if target=='spirv' else 'shader.dxil')
        reflection=folder/'reflection.json'
        for f in (binary,reflection):
            if f.exists(): f.unlink()
        args=[]
        for arg in entry['targets'][target]['arguments']:
            if arg==entry['slang_source']: arg=str(here/arg)
            elif arg=='<output>.reflection.json': arg=str(reflection)
            elif arg.startswith('<output>.'): arg=str(binary)
            if arg.startswith('-D') and '=' in arg:
                name=arg[2:].split('=',1)[0]
                if name in key_overrides: arg='-D'+name+'='+key_overrides[name]
            args.append(arg)
        cmd=[a.slangc,*args]
        r={'id':entry['id'],'target':target,'compiler_version':version,'arguments':cmd,'validation':'not_run','backend_ready':False}
        rc=execute(cmd,folder/'compile.log')
        r['compile_returncode']=rc
        if rc or not binary.is_file():
            r['validation']='compile_failed'
        else:
            r['bytes']=binary.stat().st_size; r['sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
            r['reflection']=str(reflection) if reflection.is_file() else None
            if target=='spirv':
                vc=execute([a.spirv_val,'--target-env',a.vulkan_env,binary],folder/'validate.log')
                r['validation']='binary_validator_passed' if vc==0 else 'binary_validator_failed'
                if a.spirv_dis: execute([a.spirv_dis,binary,'-o',folder/'shader.spvasm'],folder/'disassemble.log')
            elif a.dxv:
                vc=execute([a.dxv,binary],folder/'validate.log')
                r['validation']='binary_validator_passed' if vc==0 else 'binary_validator_failed'
            else: r['validation']='compiled_dxil_validator_missing'
        results.append(r)
        print(entry['id'],target,r['validation'],flush=True)
(a.out/'results.json').write_text(json.dumps(results,indent=2)+'\n',encoding='utf-8')
if not results: sys.exit('No matching source candidates.')
if any(r['validation']!='binary_validator_passed' or not r.get('reflection') for r in results): sys.exit(1)
print('Binary checks passed. Manual ABI comparison and in-game parity are still required; no entries marked backend-ready.')
