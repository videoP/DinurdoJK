#!/usr/bin/env python3
"""Offline source export from captured real pipeline inputs, no slangc needed.
DX12 seeds are exact post-override Naga HLSL. Vulkan seeds use SPIRV-Cross HLSL
source conversion, NOT approved native artifacts. Does not compile or install.
"""
import argparse,hashlib,json,re,shutil,subprocess
from pathlib import Path

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def records(run):
    for f in sorted(run.glob('record-*.txt'))+sorted(run.glob('pipeline-*.txt')):
        data=dict(line.split('=',1) for line in f.read_text(encoding='utf-8').splitlines() if '=' in line)
        yield f,data

def source_id(r):
    m=re.fullmatch(r'Some\("([^"/\\]+)"\)',r.get('source_id',''))
    return m[1] if m else None

def stage_name(s):
    return {'vertex':'vert','fragment':'frag','compute':'comp','mesh':'mesh','task':'task'}.get(s.lower())

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--capture',type=Path,required=True);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--spirv-cross',type=Path);a=ap.parse_args()
    a.out.mkdir(parents=True,exist_ok=True);rows=[];requests=[];runs=sorted({p.parent for p in a.capture.rglob('record-*.txt')}|{p.parent for p in a.capture.rglob('pipeline-*.txt')});
    cross=str(a.spirv_cross) if a.spirv_cross else shutil.which('spirv-cross')
    exported_vulkan=set()
    for run in runs:
        rec=list(records(run)); by_source={}; by_digest={};
        for f,r in rec:
            if r.get('kind')=='pipeline-request':
                requests.append({'run':run.name,'record':f.name,**r});by_source.setdefault(source_id(r),[]).append(r)
            artifact=r.get('artifact');
            if artifact and Path(artifact).name==artifact and (run/artifact).is_file():by_digest.setdefault(sha(run/artifact),[]).append(r)
        seen=set(); request_files={id(r):f.name for f,r in rec if r.get("kind")=="pipeline-request"}
        for f,r in rec:
            kind=r.get('kind'); name=r.get('artifact');
            if not name or Path(name).name!=name or not (run/name).is_file():continue
            artifact=run/name; digest=sha(artifact); jobs=[]
            if kind=='generated-hlsl-source-candidate':jobs=[(r.get('emitted_entry'),r.get('stage'),'dxil')]
            elif kind in ('vulkan-specialized-reference','client-specialized-reference'):
                # Modes 1/4 are logical SPIR-V imported by wgpu, not physical HAL output.
                if kind=='client-specialized-reference' and r.get('input_mode') not in ('2','3'):continue
                jobs=[(r.get('entry'),r.get('stage'),'spirv')]
            elif kind=='vulkan-whole-module-reference':
                jobs=[(x.get('entry'),x.get('stage'),'spirv') for x in by_source.get(source_id(r),[]) if source_id(r) and x.get('backend')=='Vulkan']
            # Native/third-party input is never auto-promoted. Record separately.
            elif kind=='passthrough-input':
                rows.append({'run':run.name,'artifact':name,'sha256':digest,'kind':kind,'status':'native-input-provenance-review-required','accepted':False});continue
            for entry,stage,target in jobs:
                if not entry or not stage:continue
                job=(digest,entry,stage.lower(),target)
                # Keep every distinct recipe origin even when its emitted shader
                # bytes are equal. Reuse candidate bytes, not coverage claims.
                origin=(job,source_id(r),r.get('constants_bits'),r.get('options'),r.get('input_mode'),r.get('physical_binding_map'),r.get('kind'),r.get('original_entry'))
                if origin in seen:continue
                seen.add(origin);token=hashlib.sha256(repr(job).encode()).hexdigest();folder=a.out/token;folder.mkdir(exist_ok=True)
                row={'run':run.name,'capture_record':f.name,'reference':name,'reference_sha256':digest,'source_id':source_id(r),'original_entry':r.get('original_entry',entry),'entry':entry,'stage':stage,'target':target,'constants_bits':r.get('constants_bits'),'accepted':False,'validation':'not-run','abi_review':'pending','candidate_source':None}
                row['origin_metadata']=r
                # A direct native BSP path enters core with a binary handle, so
                # join exact same bytes as well as original composed source IDs.
                handles={source_id(r)}-{None}
                handles.update(x['artifact'] for x in by_digest.get(digest,[]) if x.get('artifact'))
                original_entry=r.get('original_entry',entry)
                row['pipeline_request_records']=[request_files[id(q)] for h in handles for q in by_source.get(h,[]) if q.get('entry')==original_entry and q.get('stage','').lower()==stage.lower() and q.get('backend')==('Dx12' if target=='dxil' else 'Vulkan')]
                dest=folder/'candidate.slang'
                if target=='dxil':
                    shutil.copyfile(artifact,dest);row['status']='hlsl-source-exported-pending-slang-and-abi-review';row['candidate_source']=str(dest.relative_to(a.out));row['candidate_sha256']=sha(dest)
                elif token in exported_vulkan and dest.is_file():
                    row['status']='hlsl-source-exported-pending-vulkan-binding-and-slang-review';row['candidate_source']=str(dest.relative_to(a.out));row['candidate_sha256']=sha(dest);row['emitted_entry']='main (verify source/reflection)'
                elif not cross:
                    row['status']='pending-spirv-cross-source-export'
                elif not stage_name(stage):row['status']='unsupported-stage-source-export'
                else:
                    cmd=[cross,str(artifact),'--hlsl','--shader-model','60','--entry',entry,'--stage',stage_name(stage),'--output',str(dest)]
                    result=subprocess.run(cmd,capture_output=True,text=True);row['command']=cmd;row['exit_code']=result.returncode;row['diagnostics']=result.stdout+result.stderr
                    if result.returncode==0 and dest.is_file():
                        exported_vulkan.add(token)
                        row['status']='hlsl-source-exported-pending-vulkan-binding-and-slang-review';row['candidate_source']=str(dest.relative_to(a.out));row['candidate_sha256']=sha(dest);row['emitted_entry']='main (verify source/reflection)'
                        reflection=subprocess.run([cross,str(artifact),'--reflect','--entry',entry,'--stage',stage_name(stage)],capture_output=True,text=True)
                        if reflection.returncode==0:(folder/'reference-reflection.json').write_text(reflection.stdout,encoding='utf-8')
                    else:row['status']='source-export-failed'
                rows.append(row)
    report={'warning':'Generated HLSL compatibility sources are translation seeds, never approved Slang. Vulkan HLSL can change resource and interface ABI. No source is installed or selected by this tool. Capture coverage is not all possible permutations.','runs':len(runs),'pipeline_requests':requests,'entries':rows}
    (a.out/'translation-inventory.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f'{len(requests)} pipeline requests, {len(rows)} candidate/native records, {sum(bool(r.get("candidate_source")) for r in rows)} exported sources')
if __name__=='__main__':main()
