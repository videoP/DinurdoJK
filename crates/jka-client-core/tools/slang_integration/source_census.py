#!/usr/bin/env python3
"""Complete static input census + exact build-time DJK include expansion.
No declarations or captured binaries are treated as translated/approved Slang.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path
from collections import Counter
from inventory import ENTRY
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src/shader_modules/slang"))
from shared_sources import expand as expand_slang, INCLUDE as SLANG_INCLUDE, NESTED as SLANG_NESTED

ROOTS = ('crates', 'vendor/blue-water-sea-and-sky', 'vendor/smaa-0.21.0', 'vendor/dlss_wgpu-6.0.0', 'vendor/bevy-solari-ris')
MARKERS = re.compile(r'create_shader_module(?:_\w+)?\s*\(|ShaderSource\s*::\s*(?:Wgsl|SpirV|Naga)|naga_oil|make_naga_module\s*\(|process_overrides\s*\(|stage_words\s*\(|include_str!\s*\(|#import\s+|@djk-include\s+')
RAW = re.compile(r'\br(?P<h>#{0,16})"(?P<body>.*?)"(?P=h)', re.S)

def digest(b): return hashlib.sha256(b).hexdigest()

def sections(path):
    out = {}; name = None; body = []
    for line in path.read_text(encoding='utf-8').splitlines(keepends=True):
        value = line.rstrip('\n')
        if value.startswith('// @djk-section '):
            assert name is None
            name = value.removeprefix('// @djk-section '); body = []
            assert name not in out
        elif value == '// @djk-endsection':
            assert name and body and body[-1].endswith('\n')
            out[name] = ''.join(body); name = None
        elif name is not None:
            assert not value.lstrip().startswith('// @djk-'); body.append(line)
        else:
            assert not value.strip() or value.lstrip().startswith('//'), (path, line)
    assert name is None
    return out

def expand(path, library):
    out = []; refs = []; seen = set()
    for line in path.read_bytes().decode('utf-8').splitlines(keepends=True):
        if line.startswith('// @djk-include '):
            ref = line.rstrip('\r\n').removeprefix('// @djk-include ')
            assert ref not in seen and line.endswith('\n')
            seen.add(ref); f, section = ref.split('#', 1)
            body = sections(library / f)[section]
            refs.append(ref); out.append(body.replace('\n','\r\n') if line.endswith('\r\n') else body)
        else:
            assert not line.lstrip().startswith('// @djk-'); out.append(line)
    assert refs
    return ''.join(out).encode(), refs

def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('--root',type=Path,required=True);p.add_argument('--inventory',type=Path,required=True);p.add_argument('--corpus',type=Path,required=True);p.add_argument('--ninja-root',type=Path,help='separate DinurdoJK-ninja checkout');a=p.parse_args()
    root=a.root.resolve(); corpus=a.corpus; corpus.mkdir(parents=True,exist_ok=True)
    library=root/'crates/jka-client-core/src/shader_modules'; src=library.parent
    files=sorted({f for base in ROOTS for f in (root/base).rglob('*') if f.is_file() and f.suffix in ('.wgsl','.rs','.slang')})
    ninja=a.ninja_root.resolve() if a.ninja_root else None
    file_paths=[(f,f.relative_to(root)) for f in files]
    if ninja:
        file_paths.extend((f,Path('DinurdoJK-ninja')/f.relative_to(ninja)) for f in sorted((ninja/'src').rglob('*')) if f.is_file() and f.suffix in ('.wgsl','.rs','.slang'))
    templates={src/line.strip() for line in (library/'manifest.txt').read_text().splitlines() if line.strip() and not line.lstrip().startswith('#')}
    inventory=json.loads(a.inventory.read_text()); sources=[]; sites=[]; embedded=[]
    def write(path,data):
        dest=corpus/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data);return path.as_posix()
    for path,rel in file_paths:
        raw=path.read_bytes(); text=raw.decode('utf-8',errors='replace')
        if path.suffix in ('.wgsl','.slang'):
            data, refs=expand(path,library) if path in templates else (raw,[])
            if path.suffix == '.slang':
                pattern = SLANG_NESTED if path.parent.name == 'djk_shared' else SLANG_INCLUDE
                refs = [m[1].decode('ascii') for line in raw.splitlines(keepends=True) if (m := pattern.fullmatch(line))]
                if refs or path.parent.name == 'djk_shared': data = expand_slang(path)
                status = ('shared-slang-fragment' if path.parent.name == 'djk_shared' else
                          'expanded-slang-candidate' if refs else 'existing-slang-candidate')
            else:
                status = 'expanded-template-input' if refs else 'authored-input-or-composer-fragment'
            sources.append(dict(source=rel.as_posix(),kind=status,original_sha256=digest(raw),input_sha256=digest(data),bytes=len(data),includes=refs,imports=re.findall(r'(?m)^\s*#import\s+([^\n]+)',data.decode('utf-8',errors='replace')),entries=[dict(stage=m['stage'],entry=m['entry']) for m in ENTRY.finditer(data.decode('utf-8',errors='replace'))],corpus_path=write(rel,data)))
        else:
            for m in RAW.finditer(text):
                body=m['body']
                if not ENTRY.search(body) and not re.search(r'@(?:group|binding|builtin|location)\b|#import\s+|\bvar<\w+',body): continue
                line=text.count('\n',0,m.start())+1; data=body.encode(); dest=Path('embedded')/rel.parent/(rel.name+f'.L{line}.wgsl')
                embedded.append(dict(source=rel.as_posix(),line=line,sha256=digest(data),entries=[dict(stage=x['stage'],entry=x['entry']) for x in ENTRY.finditer(body)],kind='raw-string-input-or-fragment',corpus_path=write(dest,data)))
            # Report every explicit shader creation/import site. Keep context and
            # composition transforms in the same file, including generated names.
            hits=list(MARKERS.finditer(text)); relevant=bool(re.search(r'create_shader_module|ShaderSource::|naga_oil|make_naga_module|process_overrides|stage_words|\.wgsl',text))
            if relevant:
                lines=text.splitlines()
                for m in hits:
                    line=text.count('\n',0,m.start())+1
                    sites.append(dict(source=rel.as_posix(),line=line,kind=m.group(0).strip(),context='\n'.join(lines[max(0,line-2):line+3])))
                for i,line in enumerate(lines,1):
                    if re.search(r'\.replace\(|\.replace_range\(|\.push_str\(|format!\(|concat!\(',line) and re.search(r'shader|source|wgsl|fragment|vertex|entry|binding|override|surface|module|\bcore\b|\boriginal\b',line,re.I):
                        sites.append(dict(source=rel.as_posix(),line=i,kind='possible-composition-transform',context='\n'.join(lines[max(0,i-2):i+2])))
    # Reconcile family handoffs without promoting provisional ABI declarations.
    normalized=[]; missing_sources=[]; family_counts={}; lookup={}
    for family, entries in inventory.get('family_records',{}).items():
        family_counts[family]=dict(Counter(e.get('status','unknown') for e in entries))
        for e in entries:
            old=e.get('original_source',e.get('source'))
            old_entry=e.get('original_entry',e.get('entry'))
            sl=e.get('slang_source'); sp=library/'slang'/family/sl if isinstance(sl,str) else None
            exists=bool(sp and sp.is_file()); status=e.get('status','unknown')
            if status=='ported' and not exists: missing_sources.append(e.get('id'))
            n={'id':e.get('id'),'family':family,'original_source':old,'original_entry':old_entry,'stage':e.get('stage'),'call_sites':e.get('call_sites',e.get('rust_call_site',e.get('call_site'))),'conditions':e.get('conditions'),'defines':e.get('defines',{}),'family_source_status':status,'slang_source':str(sp.relative_to(root).as_posix()) if exists else None,'source_sha256':digest(expand_slang(sp)) if exists else None,'spirv_accepted':False,'dxil_accepted':False,'source_exists':exists,'reason':e.get('reason',e.get('status_detail',e.get('source_status')))}
            normalized.append(n)
            if isinstance(old,str) and isinstance(old_entry,str): lookup.setdefault((Path(old).name,old_entry,e.get('stage')),[]).append(n)
    for row in inventory['candidates']:
        matches=lookup.get((Path(row['source']).name,row['entry'],row['stage']),[])
        row['family_match_leads']=[m['id'] for m in matches]
        row['translation_status']='family-source-candidate-match; verify consuming pass' if any(m['family_source_status']=='ported' and m['source_exists'] for m in matches) else 'pending-family-source-and-ABI-review'
        row['spirv_status']='not-accepted';row['dxil_status']='not-accepted'
        row['scope_status']='unresolved-consumer-or-third-party'
    inventory['source_census']={'source_count':len(sources),'template_count':len(templates),'embedded_fragment_count':len(embedded),'consumer_and_composer_lead_count':len(sites),'sources':sources,'embedded':embedded,'consumer_and_composer_leads':sites}
    inventory['normalized_family_records']=normalized
    inventory['family_counts']=family_counts
    inventory['family_missing_source_files']=missing_sources
    inventory['remaining_family_records']=[e for e in normalized if e['family_source_status']!='ported' or not e['source_exists']]
    inventory['existing_slang_recipes']=[{'entry':'fs_world_minimal','recipe':i,'source':'crates/jka-client-core/src/shader_modules/materials/bsp_minimal.slang','spirv_status':'existing-candidate','dxil_status':'source-candidate-unapproved','sha256':digest((library/'materials'/f'slang-bsp-minimal-{i}.spv').read_bytes())} for i in range(3)]
    inventory['runtime_capture']={'status':'instrumentation added; no game capture executed','observed_pipeline_count':0,'generated_source_candidate_count':0,'validation_status':'not-run'}
    inventory['warning']='Static census, not a completed port. Expanded WGSL and extracted Rust strings are reference inputs; merged family Slang candidates retain their original unvalidated status. Runtime captures are required to enumerate dynamically generated and layout-specialized variants; no source-only record is approved.'
    a.inventory.write_text(json.dumps(inventory,indent=2)+'\n',encoding='utf-8')
    print(f'{len(sources)} source files, {len(templates)} expanded templates, {len(embedded)} embedded fragments, {len(sites)} consumer/composer leads')
if __name__=='__main__':main()
