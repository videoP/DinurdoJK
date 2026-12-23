#!/usr/bin/env python3
"""Offline, per-entry WP06 compile/evidence driver. Does not edit game or manifest.
Use the exact compiler pinned by WP08; do not install or choose a compiler here.
DXIL output is provisional until the actual WGPU HAL binding map is applied.
"""
import argparse, hashlib, json, pathlib, subprocess, shutil, sys
P = pathlib.Path(__file__).resolve().parent
M = json.loads((P/'port.json').read_text())
a = argparse.ArgumentParser(description=__doc__)
a.add_argument('--slangc', required=True, help='path to pinned slangc')
a.add_argument('--expect-version', required=True, help='exact substring of pinned slangc -version')
a.add_argument('--spirv-val', default='spirv-val')
a.add_argument('--spirv-dis', default='spirv-dis')
a.add_argument('--dxc', default='dxc', help='DXIL dumpbin reflection tool')
a.add_argument('--dxv', default='dxv', help='DXIL validator (separate from dumpbin)')
a.add_argument('--target', choices=['spirv','dxil','both'], default='both')
a.add_argument('--match', default='', help='entry ID substring; empty selects all source candidates')
args=a.parse_args()
def run(argv):
    try:
        p=subprocess.run(argv,cwd=P,text=True,encoding='utf-8',errors='replace',stdout=subprocess.PIPE,stderr=subprocess.STDOUT,check=False)
        return p.returncode,p.stdout
    except OSError as e:
        return None,str(e)
rc,version=run([args.slangc,'-version'])
if rc != 0 or args.expect_version not in version:
    sys.exit('Pinned compiler mismatch or unavailable: '+version)
(P/'out').mkdir(exist_ok=True)
results=[]
for e in M['entries']:
    if e['status']!='ported' or args.match not in e['id']: continue
    for t in ['spirv','dxil'] if args.target=='both' else [args.target]:
        spec=e['targets'][t]; argv=[args.slangc]+spec['compiler_args']; binary=P/spec['compiler_args'][-1]
        reflection=P/spec['compiler_args'][-3]
        # Avoid accidentally reporting artifacts from a previous unsuccessful run.
        for f in (binary,reflection):
            if f.exists(): f.unlink()
        rc,log=run(argv)
        (P/'out'/f'{e["id"]}.{t}.compile.log').write_text(log,encoding='utf-8')
        r={'id':e['id'],'target':t,'version':version.strip(),'args':argv,'compile_returncode':rc,'backend_ready':False}
        if rc==0 and binary.is_file():
            r.update(binary=str(binary.relative_to(P)),size_bytes=binary.stat().st_size,sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),reflection=str(reflection.relative_to(P)) if reflection.exists() else None)
            if t=='spirv':
                validations=[('validation',[args.spirv_val,'--target-env','vulkan1.1',str(binary)]),('disassembly',[args.spirv_dis,str(binary)])]
            else:
                validations=[('validation',[args.dxv,str(binary)]),('disassembly',[args.dxc,'-dumpbin',str(binary)])]
            for label,cmd in validations:
                code,text=run(cmd); fn=P/'out'/f'{e["id"]}.{t}.{label}.txt';fn.write_text(text,encoding='utf-8');r[label]={'returncode':code,'log':str(fn.relative_to(P))}
        results.append(r)
        print(e['id'],t,rc,flush=True)
(P/'out'/'compile_results.json').write_text(json.dumps(results,indent=2)+'\n',encoding='utf-8')
if not results: sys.exit('No matching source entries')
if any(r['compile_returncode']!=0 or r.get('validation',{}).get('returncode')!=0 or r.get('disassembly',{}).get('returncode')!=0 or not r.get('reflection') for r in results): sys.exit(1)
