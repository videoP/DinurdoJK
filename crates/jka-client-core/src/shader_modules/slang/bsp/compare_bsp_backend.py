#!/usr/bin/env python3
"""Compare one public or private static BSP entry on pinned Slang, without game cache writes.

Raw templates only: not the Rust-composed live fog, GI or generated vertex route.
Use exact DJK defines from the target recipe; do not treat a smoke test as a
complete gameplay or DX12 bridge validation.
"""
import argparse, hashlib, json, re, subprocess, sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent))
from shared_sources import read_source

def normalize(x):
    if not isinstance(x,dict): return x
    x=dict(x)
    for k in ('parameters','entryPoints'):
        if isinstance(x.get(k),list): x[k]=sorted(x[k],key=lambda v: json.dumps(v,sort_keys=True))
    return x

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--baseline',type=Path,required=True);p.add_argument('--candidate',type=Path,default=HERE)
    p.add_argument('--source',required=True,help="Exact BSP template basename (public or private)")
    p.add_argument('--compat',type=Path,default=HERE/'full_compat.slang',help="Public full_compat.slang used for private A/B")
    p.add_argument('--entry',required=True);p.add_argument('--slangc',required=True);p.add_argument('--spirv-val',required=True);p.add_argument('--spirv-dis')
    p.add_argument('--defines-json',type=Path,required=True,help='JSON map of exact macro names to bool/numeric Slang literal strings (DJK_ prefix required)')
    p.add_argument('--out',type=Path,required=True);a=p.parse_args()
    if not re.fullmatch(r'[A-Za-z0-9_]+_(?:private|public)\.slang',a.source):p.error('invalid BSP template basename')
    private=a.source.endswith('_private.slang')
    def resolve(root):
        q=root/('src/slang/bsp' if private else 'crates/jka-client-core/src/shader_modules/slang/bsp');return q if q.is_dir() else root
    old,new=resolve(a.baseline),resolve(a.candidate);out=a.out.resolve()
    if out.exists() and any(out.iterdir()):p.error('Choose empty output directory; do not use game cache directory.')
    out.mkdir(parents=True,exist_ok=True)
    defs=json.loads(a.defines_json.read_text());assert isinstance(defs,dict)
    for k,v in defs.items():
        assert re.fullmatch(r'DJK_[A-Za-z0-9_]+',k) and isinstance(v,str) and re.fullmatch(r'(?:true|false|[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?[uUfF]?)',v),(k,v)
    version=subprocess.run([a.slangc,'-version'],capture_output=True,text=True,check=True)
    version_text=version.stdout+version.stderr;(out/'compiler-version.txt').write_text(version_text)
    if not re.search(r'(?<!\d)2026\.8(?!\d)',version_text):raise SystemExit('Pinned Slang 2026.8 required; see compiler-version.txt')
    rt=a.source.startswith('rt_');profile='spirv_1_4' if rt else 'spirv_1_3';env='vulkan1.1spv1.4' if rt else 'vulkan1.1'
    def run(cmd,log):
        r=subprocess.run(cmd,capture_output=True,text=True,errors='replace',timeout=180);log.write_text(r.stdout+r.stderr,encoding='utf-8')
        if r.returncode:raise SystemExit(f'Failed ({r.returncode}): {log}')
    results=[]
    for label,root in [('baseline',old),('candidate',new)]:
        d=out/label;d.mkdir();s=read_source(root/a.source);m=re.search(r'\[shader\("(vertex|fragment)"\)\]\s+\w+\s+'+re.escape(a.entry)+r'\(',s)
        if not m:raise SystemExit(f'Entry not in {root/a.source}: {a.entry}')
        stage=m[1];f=d/a.source;f.write_text(s,encoding='utf-8');(d/'full_compat.slang').write_text(read_source(a.compat if private else root/'full_compat.slang'),encoding='utf-8')
        binary=d/'stage.spv';reflect=d/'reflection.json'
        cmd=[a.slangc,str(f),'-target','spirv','-profile',profile,'-entry',a.entry,'-stage',stage,'-emit-spirv-directly','-fvk-use-entrypoint-name','-fvk-use-gl-layout','-matrix-layout-row-major','-O2']
        for k,v in sorted(defs.items()):cmd.extend(['-D',f'{k}={v}'])
        cmd+=['-reflection-json',str(reflect),'-o',str(binary),'-I',str(d)]
        (d/'command.json').write_text(json.dumps(cmd,indent=2));run(cmd,d/'compile.log');run([a.spirv_val,'--target-env',env,str(binary)],d/'validate.log')
        if a.spirv_dis:run([a.spirv_dis,str(binary),'-o',str(d/'stage.spvasm')],d/'disassemble.log')
        blob=binary.read_bytes();assert len(blob)>=20 and len(blob)%4==0 and blob[:4]==b'\x03\x02\x23\x07'
        results.append({'label':label,'bytes':len(blob),'sha256':hashlib.sha256(blob).hexdigest(),'reflection':normalize(json.loads(reflect.read_text())), 'stage':stage})
    equal=results[0]['reflection']==results[1]['reflection'];stage_equal=results[0]['stage']==results[1]['stage'];report={'source':a.source,'entry':a.entry,'profile':profile,'defines':defs,'reflection_equal':equal,'stage_equal':stage_equal,'binary_equal':results[0]['sha256']==results[1]['sha256'],'results':results}
    (out/'comparison.json').write_text(json.dumps(report,indent=2));print(json.dumps({k:v for k,v in report.items() if k!='results'},indent=2))
    if not equal or not stage_equal:raise SystemExit('Reflection or stage differs; review before merging.')
    print('Both raw stages compiled and validated; reflection matches. Inspect binary/disassembly and test runtime composition separately.')
if __name__=='__main__':main()
