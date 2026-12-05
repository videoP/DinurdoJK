#!/usr/bin/env python3
"""Offline WP02 validation; no Cargo, game binary, driver cache or runtime changes."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--slangc', help='Explicit path to the pinned developer SDK compiler')
parser.add_argument('--target', choices=['spirv', 'dxil', 'both'], default='both')
parser.add_argument('--entry', action='append', help='Exact stable entry ID; repeat to choose several. Default: representative slice.')
parser.add_argument('--all', action='store_true', help='Compile every inventoried live host stage recipe, including generated source variants.')
parser.add_argument('--recipe', action='append', help='Exact recipe ID from port.json; repeat to select.')
parser.add_argument('--route', action='append', help='Exact host route ID; compile every distinct stage recipe it uses.')
parser.add_argument('--list', action='store_true', help='List selected compile jobs without a compiler.')
parser.add_argument('--include-dormant', action='store_true', help='With --all, also compile all seven translated but unregistered entries.')
parser.add_argument('--define', action='append', default=[], metavar='DJK_NAME=VALUE', help='Filter selected recipes by their existing compile-time values; no invented permutations.')
parser.add_argument('--out', default='validation', help='Output directory relative to the family. No normal game build directories are used.')
args = parser.parse_args()
manifest = json.loads((ROOT/'port.json').read_text())
representative = {'models.md3.vs_main','models.md3.fs_main','models.ghoul2_skin.vs_main','models.ghoul2_skin.fs_main','models.ghoul2_skin_compute.cs_main','models.cloth_gpu.cs_tick','models.cloth_unified.predict','models.cloth_unified.solve_distance','models.md3_encoded.fs_unlit_fog_black','models.ghoul2_skin_encoded.fs_stage_mask_blend','models.transfer_msaa.encode','models.transfer_msaa.decode'}
all_candidates = {e['id']:e for e in manifest['entries'] if e['status']=='ported'}
recipes = {q['id']:q for q in manifest['stage_recipes']}
routes = {r['id']:r for r in manifest['pipeline_routes']}
if args.all and (args.entry or args.recipe or args.route):
    sys.exit('--all is exclusive with --entry, --recipe and --route')
if args.include_dormant and not args.all:
    sys.exit('--include-dormant requires --all (individual dormant entries may also use --entry)')
def dormant_recipe(e):
    defs=e['specialization_defaults']; digest=hashlib.sha256(json.dumps(defs,sort_keys=True).encode()).hexdigest()[:12]
    return {'id':e['id']+'.'+digest,'entry_id':e['id'],'defines':defs,'route_ids':[]}
selected={}
if args.all:
    selected.update(recipes)
    if args.include_dormant:
        for e in all_candidates.values():
            if not e['live']:
                q=dormant_recipe(e); selected[q['id']]=q
else:
    for eid in args.entry or ([] if args.recipe or args.route else sorted(representative)):
        if eid not in all_candidates:sys.exit('Unknown/non-candidate entry ID: '+eid)
        e=all_candidates[eid]
        qs=[recipes[k] for k in e['recipe_ids']] if e['live'] else [dormant_recipe(e)]
        if not args.entry: # representative mode uses one reachable default recipe per entry
            qs=[next((q for q in qs if q['defines']==e['specialization_defaults']),qs[0])]
        for q in qs:selected[q['id']]=q
    for key in args.recipe or []:
        if key not in recipes:sys.exit('Unknown live recipe: '+key)
        selected[key]=recipes[key]
    for key in args.route or []:
        if key not in routes:sys.exit('Unknown route: '+key)
        for variant in routes[key]['variants']:
            for rid in variant['stage_recipes'].values():selected[rid]=recipes[rid]
try:
    filters=dict(x.split('=',1) for x in args.define)
except ValueError:
    sys.exit('--define must be NAME=VALUE')
if filters:
    if any(not any(q['defines'].get(k)==v for q in selected.values()) for k,v in filters.items()):
        sys.exit('No selected recipe has the requested specialization value.')
    selected={k:q for k,q in selected.items() if all(q['defines'].get(n)==v for n,v in filters.items())}
if not selected:sys.exit('No matching stage recipes')
if args.list:
    for k,q in sorted(selected.items()):print(k,json.dumps(q['defines'],sort_keys=True))
    print(f'{len(selected)} stage recipes; {len(selected)*(2 if args.target=="both" else 1)} target compile jobs.')
    sys.exit(0)
if not args.slangc:sys.exit('Supply --slangc with the pinned developer SDK compiler path.')
compiler = shutil.which(args.slangc)
if not compiler:
    sys.exit('Backend validation unavailable: Slang 2026.8 not installed. Source inventory remains complete; use --all --list to inspect every planned job.')
version = subprocess.run([compiler, '-version'], capture_output=True, text=True)
version_text = (version.stdout + version.stderr).strip()
if version.returncode or '2026.8' not in version_text:
    sys.exit(f'Expected pinned Slang 2026.8; found {version_text!r}.')
out = (ROOT/args.out).resolve()
if ROOT not in out.parents:
    sys.exit('Output must be a child of the package directory.')
out.mkdir(parents=True, exist_ok=True)
report = {'compiler':version_text, 'entries':[]}

def run(argv, logfile):
    result = subprocess.run(argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
    logfile.write_text(result.stdout, encoding='utf-8')
    return result.returncode

for recipe_id,q in sorted(selected.items()):
    key=q['entry_id']; e=all_candidates[key]
    for target in ('spirv','dxil') if args.target=='both' else (args.target,):
        defs=dict(q['defines'])
        suffix = recipe_id.rsplit('.',1)[1]
        prefix = out/f'{key}.{target}.{suffix}'
        artifact = Path(str(prefix)+('.spv' if target=='spirv' else '.dxil'))
        refl = Path(str(prefix)+'.reflection.json')
        log = Path(str(prefix)+'.compile.log')
        # Reconstruct flags from the manifest, excluding the default -D arguments.
        flags = e['targets'][target]['arguments']; argv=[compiler]+flags[:flags.index('-D')] if '-D' in flags else [compiler]+flags
        for k,v in sorted(defs.items()): argv+=['-D',f'{k}={v}']
        argv+=['-reflection-json',str(refl),'-o',str(artifact)]
        for path in (artifact,refl):
            if path.exists(): path.unlink() # only this recipe's stale evidence
        code=run(argv,log)
        row={'id':key,'recipe_id':recipe_id,'route_ids':q['route_ids'],'target':target,'defines':defs,'command':argv,'compiler_exit':code,'compiler_log':log.name,'validation':'compile failed' if code else 'not validated','interface_review':'pending manual comparison to port.json and WGPU pipeline layout'}
        if not code and artifact.is_file():
            row.update(artifact=artifact.name,bytes=artifact.stat().st_size,sha256=hashlib.sha256(artifact.read_bytes()).hexdigest(),reflection=refl.name if refl.is_file() else None)
            if target=='spirv':
                validator=shutil.which('spirv-val'); dis=shutil.which('spirv-dis')
                if validator:
                    rc=run([validator,'--target-env','vulkan1.1',str(artifact)],Path(str(prefix)+'.val.log'))
                    row['validation']='spirv-val passed' if rc==0 else 'spirv-val failed'
                else: row['validation']='blocked: spirv-val not found'
                if dis: row['disassembly_exit']=run([dis,str(artifact)],Path(str(prefix)+'.dis.txt'))
            else:
                dxc=shutil.which('dxc'); dxv=shutil.which('dxv')
                if dxc: row['dumpbin_exit']=run([dxc,'-dumpbin',str(artifact)],Path(str(prefix)+'.dump.txt'))
                if dxv:
                    rc=run([dxv,str(artifact)],Path(str(prefix)+'.val.log'))
                    row['validation']='dxv passed' if rc==0 else 'dxv failed'
                else: row['validation']='blocked: independent dxv unavailable (DXC dump is not validation)'
        elif not code:
            row['validation']='compile returned success without expected artifact'
        report['entries'].append(row)
        (out/'report.json').write_text(json.dumps(report,indent=2)+'\n', encoding='utf-8')
        print(f"{recipe_id} {target}: {row['validation']}",flush=True)
print(f'Report: {out / "report.json"}')
print('No entry is backend-ready until reflected interface and in-game parity are accepted by WP08.')
sys.exit(1 if any(r['validation'] not in ('spirv-val passed','dxv passed') for r in report['entries']) else 0)
