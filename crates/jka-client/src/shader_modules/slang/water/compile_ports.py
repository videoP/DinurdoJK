#!/usr/bin/env python3
"""Offline compile/inspect source candidates only. Never edits port.json or enables a backend.
Run with the workspace's exact pinned slangc, SPIR-V tools and DXIL tools.
"""
import argparse, hashlib, json, pathlib, subprocess, sys
p=argparse.ArgumentParser(__doc__)
p.add_argument('--slangc',required=True);p.add_argument('--expected-version',required=True)
p.add_argument('--spirv-val',required=True);p.add_argument('--spirv-dis',required=True)
p.add_argument('--dxc',required=True);p.add_argument('--dxv',help='DXIL validator executable; required to mark validator pass')
p.add_argument('--out',required=True,type=pathlib.Path);p.add_argument('--match',default='',help='substring of stable entry ID')
p.add_argument('--include-candidates',action='store_true',help='Attempt pending entries that have a translated source; never implies ready')
p.add_argument('--target',choices=['spirv','dxil','both'],default='both');a=p.parse_args()
root=pathlib.Path(__file__).resolve().parent; a.out.mkdir(parents=True,exist_ok=True)
def run(cmd,log):
 try:
  r=subprocess.run([str(x) for x in cmd],capture_output=True,text=True,errors='replace'); log.write_text(r.stdout+r.stderr,encoding='utf-8');return r.returncode
 except OSError as exc:log.write_text(str(exc),encoding='utf-8');return 127
version_log=a.out/'slang-version.txt'
if run([a.slangc,'-version'],version_log) or a.expected_version not in version_log.read_text():sys.exit('Workspace compiler pin mismatch; see slang-version.txt')
manifest=json.loads((root/'port.json').read_text()); results=[]
for e in manifest['entries']:
 if (e['status']!='ported' and not a.include_candidates) or not e.get('slang_source') or a.match not in e['id']:continue
 for t in ('spirv','dxil'):
  if a.target not in (t,'both'):continue
  # ID hashed to short Windows-safe path, preserve stable ID in report.
  stem=e['slang_source'].removesuffix('.slang')+'_'+e['slang_entry']+'_'+hashlib.sha256(e['id'].encode()).hexdigest()[:8]
  d=a.out/t/stem;d.mkdir(parents=True,exist_ok=True)
  binary=d/('shader.spv' if t=='spirv' else 'shader.dxil');reflection=d/'reflection.json'
  for f in (binary,reflection):f.unlink(missing_ok=True)
  args=[str(reflection) if x=='<entry>.reflection.json' else x for x in e['targets'][t]['arguments']]
  cmd=[a.slangc,root/e['slang_source'],*args,'-o',binary]
  r={'id':e['id'],'target':t,'compiler_version':version_log.read_text().strip(),'command':[str(x) for x in cmd],'backend_ready':False}
  rc=run(cmd,d/'compile.log');r['compile_returncode']=rc
  if rc==0 and binary.is_file():
   r.update(bytes=binary.stat().st_size,sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),reflection=str(reflection) if reflection.exists() else None)
   if t=='spirv':
    r['validator_returncode']=run([a.spirv_val,'--target-env','vulkan1.1',binary],d/'validate.log');r['disassembly_returncode']=run([a.spirv_dis,binary],d/'disassembly.txt')
   else:
    r['disassembly_returncode']=run([a.dxc,'-dumpbin',binary],d/'disassembly.txt')
    r['validator_returncode']=run([a.dxv,binary],d/'validate.log') if a.dxv else None
   r['abi_review']='manual comparison required; never auto-enable'
  results.append(r)
(a.out/'report.json').write_text(json.dumps(results,indent=2)+'\n',encoding='utf-8')
print(f'{len(results)} target attempts; review report.json; no pipeline enabled')
if not results or any(r['compile_returncode'] or r.get('validator_returncode')!=0 or r.get('disassembly_returncode')!=0 or not r.get('reflection') for r in results):sys.exit(1)
