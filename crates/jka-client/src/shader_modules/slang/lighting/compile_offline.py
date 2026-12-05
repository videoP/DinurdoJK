"""Standalone candidate compiler. No Cargo/game builds. Does not enable native shaders."""
import argparse, hashlib, json, pathlib, subprocess
p = argparse.ArgumentParser(); p.add_argument('--slangc', required=True); p.add_argument('--spirv-val', required=True); p.add_argument('--dxc'); a=p.parse_args()
root=pathlib.Path(__file__).resolve().parent; dest=root/'offline-results'; dest.mkdir(exist_ok=True)
def run(cmd):
    try:
        p=subprocess.run(cmd,cwd=root,capture_output=True,text=True,errors='replace'); return {'command':cmd,'returncode':p.returncode,'stdout':p.stdout,'stderr':p.stderr}
    except OSError as e: return {'command':cmd,'returncode':-1,'stderr':str(e)}
version=run([a.slangc,'-version']); print(version)
if version['returncode'] != 0 or '2026.8' not in version.get('stdout','')+version.get('stderr',''): raise SystemExit('Pinned Slang 2026.8 required')
report={'compiler':version,'entries':[]}
for e in json.loads((root/'port.json').read_text())['entries']:
    if e['status']!='ported' or e.get('requires_consumer_assembly'): continue
    for target,t in e['targets'].items():
        args=t['arguments'][:]
        for option in ('-reflection-json','-o'):
            i=args.index(option)+1; args[i]=str(dest/args[i])
        binary=pathlib.Path(args[args.index('-o')+1]); reflection=pathlib.Path(args[args.index('-reflection-json')+1]); binary.unlink(missing_ok=True); reflection.unlink(missing_ok=True)
        result={'id':e['id'],'target':target,'compile':run([a.slangc,*args]),'ready':False}
        if result['compile']['returncode']==0 and binary.exists():
            data=binary.read_bytes(); result.update(size=len(data),sha256=hashlib.sha256(data).hexdigest(),reflection=reflection.name if reflection.exists() else None)
            if target=='spirv': result['validation']=run([a.spirv_val,'--target-env',t.get('validator_env','vulkan1.1'),str(binary)])
            elif a.dxc: result['dxil_dump_not_validation']=run([a.dxc,'-dumpbin',str(binary)])
        report['entries'].append(result); (dest/'report.json').write_text(json.dumps(report,indent=2)); print(e['id'],target,result['compile']['returncode'])
if any(e['compile']['returncode'] or e.get('validation',{}).get('returncode',0) for e in report['entries']): raise SystemExit(1)
