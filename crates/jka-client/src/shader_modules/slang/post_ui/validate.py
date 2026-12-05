#!/usr/bin/env python3
"""Offline compiler evidence; no Cargo, no game build, no cache edits.
Requires an explicitly confirmed workspace Slang version. Never promotes runtime readiness.
"""
import argparse, hashlib, json, shutil, subprocess, sys
from pathlib import Path

BASE = Path(__file__).resolve().parent
p = argparse.ArgumentParser()
p.add_argument('--slangc', required=True, help='Path to workspace-pinned slangc')
p.add_argument('--expected-version', required=True, help='Exact version substring from the workspace toolchain pin')
p.add_argument('--spirv-val', default='spirv-val')
p.add_argument('--spirv-dis', default='spirv-dis')
p.add_argument('--dxc', default='dxc')
p.add_argument('--dxv', default='dxv', help='DXIL validator; optional if unavailable, never reports validated without it')
p.add_argument('--target', choices=['spirv','dxil','both'], default='both')
p.add_argument('--match', default='', help='Only IDs containing this substring')
p.add_argument('--post-mask', action='append', type=lambda s:int(s,0), default=[], help='Compile a concrete standard post feature mask; repeat as needed')
a = p.parse_args()
if any(m < 0 or (m != 0xffffffff and m & ~0x5ff) for m in a.post_mask):
    p.error('post mask must be a submask of 0x5ff or 0xffffffff')

def resolve(s):
    return shutil.which(s) or (str(Path(s).resolve()) if Path(s).is_file() else None)

def invoke(args, log):
    proc = subprocess.run(args, cwd=BASE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
    log.write_text(proc.stdout, encoding='utf-8')
    return proc.returncode == 0, proc.stdout

compiler = resolve(a.slangc)
if not compiler:
    sys.exit('Pinned slangc not found; no artifacts built.')
version = subprocess.run([compiler,'-version'], capture_output=True, text=True)
version_text = (version.stdout + version.stderr).strip()
if version.returncode or a.expected_version not in version_text:
    sys.exit('Compiler version did not match pin: '+version_text)
manifest=json.loads((BASE/'port.json').read_text())
root=BASE/'offline_evidence'; root.mkdir(exist_ok=True)
results=[]
entries=[]
for e in manifest['entries']:
    if a.post_mask and e['id'] in ('post_ui.post.fs_main','post_ui.post.fs_main.public_stub'):
        for mask in dict.fromkeys(a.post_mask):
            import copy
            variant=copy.deepcopy(e)
            variant['id'] += f'.mask_{mask:08x}'
            for t in variant['targets'].values():
                t['arguments']=[f'DJK_POST_FEATURES=0x{mask:08x}u' if arg.startswith('DJK_POST_FEATURES=') else arg for arg in t['arguments']]
            entries.append(variant)
    else:
        entries.append(e)
for e in entries:
    if e['status'] != 'ported' or a.match not in e['id']: continue
    for target in ('spirv','dxil') if a.target=='both' else (a.target,):
        folder=root/e['id']/target; folder.mkdir(parents=True,exist_ok=True)
        binary=folder/('shader.spv' if target=='spirv' else 'shader.dxil')
        reflection=folder/'reflection.json'
        for stale in (binary,reflection,folder/'disassembly.txt',folder/'validation.txt'):
            if stale.exists(): stale.unlink()
        args=[compiler]+e['targets'][target]['arguments']+['-reflection-json',str(reflection),'-o',str(binary)]
        r={'id':e['id'],'target':target,'compiler_version':version_text,'arguments':args,'runtime_ready':False}
        compiled,_=invoke(args,folder/'compile.txt')
        r['compiled']=compiled and binary.is_file()
        if r['compiled']:
            r['size']=binary.stat().st_size;r['sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
            r['reflection']=str(reflection.relative_to(BASE)) if reflection.is_file() else None
            validator=resolve(a.spirv_val if target=='spirv' else a.dxv)
            dis=resolve(a.spirv_dis if target=='spirv' else a.dxc)
            if validator:
                validate_args=[validator,'--target-env','vulkan1.1',str(binary)] if target=='spirv' else [validator,str(binary)]
                ok,_=invoke(validate_args,folder/'validation.txt');r['validation_status']='passed' if ok else 'failed'
            else:r['validation_status']='blocked: validator not found'
            if dis:
                dis_args=[dis,str(binary)] if target=='spirv' else [dis,'-dumpbin',str(binary)]
                ok,_=invoke(dis_args,folder/'disassembly.txt');r['disassembly']=str((folder/'disassembly.txt').relative_to(BASE)) if ok else None
            else:r['disassembly']=None
        else:r['validation_status']='compile failed'
        print(e['id'],target,r['validation_status'],flush=True);results.append(r)
        (root/'results.json').write_text(json.dumps(results,indent=2)+'\n')
if not results:sys.exit('No matching entries')
if any(r['validation_status']!='passed' or not r.get('reflection') or not r.get('disassembly') for r in results):sys.exit(1)
