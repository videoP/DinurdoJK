#!/usr/bin/env python3
"""Compile Phase 5 and shared models with the same pinned SDK; compare reflection.

The source comparison is not a substitute for this test or in-game parity.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
from model_variant_source import VARIANTS
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from shared_sources import expand

ROOT = Path(__file__).resolve().parent
MODEL_PATH = Path('crates/jka-client-core/src/shader_modules/slang/models')


def canonical_reflection(path):
    data = json.loads(path.read_text(encoding='utf-8-sig'))
    # Top-level parameter/entry declaration order is not ABI. Keep all nested
    # field/parameter order, offsets, strides, types and binding metadata.
    for key in ('parameters', 'entryPoints'):
        if isinstance(data.get(key), list):
            data[key] = sorted(data[key], key=lambda x: (x.get('name',''), json.dumps(x, sort_keys=True)))
    return data


def run(command, cwd, log):
    result = subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
    log.write_text(result.stdout, encoding='utf-8')
    return result.returncode


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--baseline', type=Path, help='Unmodified Phase 5 checkout or models directory')
    ap.add_argument('--slangc', help='Pinned Slang 2026.8 compiler')
    ap.add_argument('--spirv-val', default='spirv-val')
    ap.add_argument('--dxv', default='dxv')
    ap.add_argument('--target', choices=['spirv','dxil','both'], default='spirv')
    ap.add_argument('--recipe', action='append', help='Exact recipe ID; default all affected live recipes')
    ap.add_argument('--list', action='store_true')
    ap.add_argument('--out', type=Path, help='New empty directory for compilation evidence')
    a=ap.parse_args()
    manifest=json.loads((ROOT/'port.json').read_text())
    entries={e['id']:e for e in manifest['entries'] if Path(e.get('slang_source') or '').stem in VARIANTS and e['status']=='ported'}
    jobs={q['id']:q for q in manifest['stage_recipes'] if q['entry_id'] in entries}
    if a.recipe:
        if any(k not in jobs for k in a.recipe): ap.error('Unknown or unaffected recipe')
        jobs={k:jobs[k] for k in a.recipe}
    targets=['spirv','dxil'] if a.target=='both' else [a.target]
    print(f'{len(jobs)} affected live recipes x {len(targets)} targets x 2 trees = {len(jobs)*len(targets)*2} compiler invocations')
    if a.list:
        for k in sorted(jobs): print(k)
        return 0
    if not a.baseline or not a.slangc or not a.out: ap.error('--baseline, --slangc, --out required')
    compiler=shutil.which(a.slangc)
    if not compiler: ap.error('slangc unavailable')
    compiler=str(Path(compiler).resolve())
    version=subprocess.run([compiler,'-version'],capture_output=True,text=True)
    if version.returncode or '2026.8' not in version.stdout+version.stderr: ap.error('Expected pinned Slang 2026.8')
    validators={t:shutil.which(a.spirv_val if t=='spirv' else a.dxv) for t in targets}
    if any(v is None for v in validators.values()): ap.error('Required target validator unavailable: '+str(validators))
    validators={t:str(Path(v).resolve()) for t,v in validators.items()}
    baseline=a.baseline.resolve(); baseline=baseline/MODEL_PATH if (baseline/MODEL_PATH).is_dir() else baseline
    if baseline==ROOT: ap.error('Baseline must be the pre-migration tree')
    baseline_manifest=json.loads((baseline/'port.json').read_text())
    if baseline_manifest['stage_recipes']!=manifest['stage_recipes'] or baseline_manifest['entries']!=manifest['entries']:
        ap.error('Baseline recipe or entry records differ')
    out=a.out.resolve()
    if out.exists() and any(out.iterdir()): ap.error('Evidence output must be empty')
    out.mkdir(parents=True,exist_ok=True)
    stages={}
    for label,source in [('baseline',baseline),('candidate',ROOT)]:
        directory=out/label; directory.mkdir(); stages[label]=directory
        for stem in VARIANTS:
            (directory/(stem+'.slang')).write_bytes(expand(source/(stem+'.slang')))
    report={'compiler_version':(version.stdout+version.stderr).strip(),'results':[]}
    for rid,q in sorted(jobs.items()):
        entry=entries[q['entry_id']]
        for t in targets:
            row={'recipe':rid,'entry':entry['id'],'target':t,'defines':q['defines'],'trees':{}}
            reflected={}; hashes={}
            for label,cwd in stages.items():
                prefix=cwd/(rid+'.'+t); ext='.spv' if t=='spirv' else '.dxil'
                artifact=Path(str(prefix)+ext); reflection=Path(str(prefix)+'.reflection.json')
                flags=entry['targets'][t]['arguments']; flags=flags[:flags.index('-D')] if '-D' in flags else flags[:]
                if flags[0]!=entry['slang_source']: raise ValueError('Unexpected source argument')
                for k,v in sorted(q['defines'].items()): flags+=['-D',f'{k}={v}']
                rc=run([compiler,*flags,'-reflection-json',str(reflection),'-o',str(artifact)],cwd,Path(str(prefix)+'.compile.log'))
                evidence={'compile_exit':rc,'validator_exit':None}
                if rc==0 and artifact.is_file() and reflection.is_file():
                    command=[validators[t],*(['--target-env','vulkan1.1'] if t=='spirv' else []),str(artifact)]
                    evidence['validator_exit']=run(command,cwd,Path(str(prefix)+'.validate.log'))
                    reflected[label]=canonical_reflection(reflection)
                    hashes[label]=hashlib.sha256(artifact.read_bytes()).hexdigest()
                    evidence['binary_sha256']=hashes[label]
                row['trees'][label]=evidence
            row['reflection_match']=len(reflected)==2 and reflected['baseline']==reflected['candidate']
            row['binary_identical']=len(hashes)==2 and hashes['baseline']==hashes['candidate']
            row['passed']=row['reflection_match'] and all(e['compile_exit']==0 and e['validator_exit']==0 for e in row['trees'].values())
            report['results'].append(row)
            (out/'report.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
            print(f'{rid} {t}: {"PASS" if row["passed"] else "FAIL/REVIEW"}; binary_identical={row["binary_identical"]}',flush=True)
    passed=sum(r['passed'] for r in report['results']); print(f'{passed}/{len(report["results"])} passed; evidence {out/"report.json"}')
    return 0 if passed==len(report['results']) else 1

if __name__=='__main__': sys.exit(main())
