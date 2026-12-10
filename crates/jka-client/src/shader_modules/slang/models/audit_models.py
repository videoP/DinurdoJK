#!/usr/bin/env python3
"""Static coverage audit against the supplied client source, without Slang or Cargo."""
import argparse, hashlib, json, re
from pathlib import Path
ROOT=Path(__file__).resolve().parent
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--source-root',type=Path,default=ROOT.parents[2],help='jka-client/src')
p.add_argument('--skip-reference-hashes',action='store_true',help='Permit changed reference files, but still check entry and host binding coverage')
a=p.parse_args(); R=a.source_root; J=json.loads((ROOT/'port.json').read_text()); E={e['id']:e for e in J['entries']}; recipes={r['id']:r for r in J['stage_recipes']}; routes={r['id']:r for r in J['pipeline_routes']}
def check(condition,message):
    if not condition: raise SystemExit('FAIL: '+message)
def sha(path):return hashlib.sha256(path.read_bytes().replace(b'\r\n', b'\n')).hexdigest()
def read(n):return (R/n).read_text(encoding='utf-8')
def uncomment(s):return re.sub(r'//[^\n]*|/\*.*?\*/','',s,flags=re.S)
def expand(n):
    def inc(m):
        s=read('shader_modules/'+m[1]); b=re.search(r'^// @djk-section '+m[2]+r'\s*\n(.*?)^// @djk-endsection',s,re.M|re.S);check(b is not None,'missing section '+m[0]);return b[1]
    return re.sub(r'^// @djk-include (\S+)#(\w+)\s*$',inc,read(n),flags=re.M)
def wg_entries(s):return set(re.findall(r'@(vertex|fragment|compute)\s*(?:@workgroup_size\([^)]*\)\s*)?fn\s+(\w+)\s*\(',uncomment(s)))
def port_entries(stem):return {(e['stage'],e['entry']) for e in E.values() if e['status']=='ported' and e['slang_source']==stem+'.slang'}
if not a.skip_reference_hashes:
    for name,digest in J['reference_inputs'].items():check(sha(R/name)==digest,'changed reference '+name)
for src in J['sources']:
    path=ROOT/src['source'];check(sha(path)==src['sha256'],'changed Slang source '+path.name)
    s=path.read_text(); actual=set(re.findall(r'\[shader\("(vertex|fragment|compute)"\)\]\s*(?:\[numthreads\([^)]*\)\]\s*)?\w+\s+(\w+)\(',s))
    check(actual==port_entries(path.stem),'source inventory mismatch '+path.name)
    check(len(actual)==src['entry_count'],'entry count '+path.name)
    bindings=re.findall(r'\[\[vk::binding\((\d+),\s*(\d+)\)\]\]',s);check(len(bindings)==len(set(bindings)),'duplicate resource binding '+path.name)
for stem in ('md3','ghoul2_skin'):
    actual=wg_entries(expand(stem+'.wgsl'))
    # V6 appends these two fragments to the selected model module at runtime.
    receiver=(ROOT.parent/'lighting'/'capsule_receiver.slang').read_text()
    receiver_entries=set(re.findall(r'\[shader\("(fragment)"\)\]\s*\w+\s+(\w+)\(',receiver))
    check(receiver_entries=={('fragment','fs_capsule_receiver'),('fragment','fs_capsule_receiver_alpha')},'capsule receiver composition mismatch')
    expected=port_entries(stem)|port_entries(stem+'_glass')|receiver_entries
    check(actual==expected,stem+' expanded base entry mismatch: '+str(actual^expected))
    # Rust generates legacy encoded by changing one constant; only the eligible modes are live.
    check(port_entries(stem+'_encoded')=={('fragment',x) for x in ('fs_unlit','fs_unlit_fog_black','fs_stage_mask_blend')},stem+' encoded coverage')
    check('static const bool LEGACY_ENCODED_BLEND = true;' in (ROOT/(stem+'_encoded.slang')).read_text(),stem+' encoded constant')
    check('static const bool LEGACY_ENCODED_BLEND = false;' in (ROOT/(stem+'.slang')).read_text(),stem+' ordinary constant')
    fixture_live={e['entry'] for e in E.values() if e.get('slang_source')==stem+'_fixture.slang' and e.get('live')}
    check(fixture_live=={'vs_main','fs_main','fs_mask'},stem+' fixture host coverage')
for stem in ('ghoul2_skin_compute','cloth_gpu','cloth_unified'):
    s=expand(stem+'.wgsl') if stem!='cloth_unified' else read(stem+'.wgsl');check(wg_entries(s)==port_entries(stem),stem+' compute entry mismatch')
# Compare the exact Rust dispatch enums and per-kernel storage group layouts.
for stem,kind in [('cloth_gpu','Pass'),('cloth_unified','Kernel')]:
    host=read('renderer/models/'+stem+'.rs'); impl=host.split('impl '+kind+' {',1)[1]; names=impl.split('fn bindings',1)[0]
    mapping=dict(re.findall(r'(?:Self|Pass|Kernel)::(\w+)\s*=>\s*"(\w+)"',names)); live={e['entry'] for e in E.values() if e.get('slang_source')==stem+'.slang' and e.get('live')}
    check(set(mapping.values())==live,stem+' Rust entry list mismatch')
    body=impl.split('fn bindings',1)[1].split('\n    }',1)[0]
    seen=set()
    for choices,nums in re.findall(r'((?:(?:Self|Pass|Kernel)::\w+\s*(?:\|\s*)?)+)\s*=>\s*&\[([^\]]*)\]',body):
        bindings={int(x) for x in re.findall(r'\d+',nums)}
        for name in re.findall(r'(?:Self|Pass|Kernel)::(\w+)',choices):
            seen.add(name)
            e=E['models.'+stem+'.'+mapping[name]];expected={b['binding'] for b in e['expected_bindings'] if b['group']==0}
            check(bindings==expected,e['id']+' group 0 binding mismatch')
    check(seen==set(mapping),'missing binding arm '+stem)
    print(stem+': '+str(len(live))+' host kernels; group 0 contracts match')
legacy=read('renderer/models/legacy_blend.rs')
for stem in ('transfer','transfer_msaa','scene_resolve'):
    literal=re.search(r'const '+stem.upper()+r': &str = r#"(.*?)"#;',legacy,re.S);check(literal is not None,'missing literal '+stem);check(wg_entries(literal[1])==port_entries(stem),'literal entry mismatch '+stem)
# Exact mode domains from the host, not a hand-picked representative set.
alpha=set(re.findall(r'DynamicModelAlphaMode::(\w+)',re.search(r'DYNAMIC_MODEL_ALPHA_ORDER:.*?=\s*\[(.*?)\];',read('renderer/api.rs'),re.S)[1]))
for stem in ('md3','ghoul2_skin'):
    modes={r['alpha_modes'][0] for r in routes.values() if r['id'].startswith('models.route.'+stem+'.ordinary.')};check(modes==alpha,stem+' alpha modes mismatch')
    for route,path in [('encoded','legacy_blend.rs'),('fixture','fixture_lighting.rs')]:
        eligible=read('renderer/models/'+path).split('fn eligible(',1)[1].split('\n}',1)[0];modes=set(re.findall(r'(?:Mode|DynamicModelAlphaMode)::(\w+)',eligible)); actual={r['alpha_modes'][0] for r in routes.values() if r['id'].startswith('models.route.'+stem+'.'+route+'.')};check(modes==actual,stem+' '+route+' eligibility mismatch')
for e in E.values():
    if e['status']!='ported':check('owner' in e,'unowned pending source '+e['id']);continue
    check(bool(e['recipe_ids'])==e['live'],'live coverage '+e['id'])
    for k in e['recipe_ids']:check(recipes[k]['entry_id']==e['id'],'entry/recipe mismatch '+k)
for r in routes.values():
    for v in r['variants']:
        for stage,key in v['stage_recipes'].items():
            q=recipes[key]; e=E[q['entry_id']];check(e['stage']==stage and r['stages'][stage]==e['id'],'wrong stage pairing '+r['id']);check(r['id'] in q['route_ids'],'missing reverse route '+key)
            for host in v['host_defines']:
                for k,val in q['defines'].items():
                    if k in host:check(host[k]==val,'wrong specialization '+key)
for q in recipes.values():
    e=E[q['entry_id']];check(q['route_ids'] and all(r in routes for r in q['route_ids']),'orphan recipe '+q['id']);check(set(q['defines'])==set(e['specialization_defaults']),'macro keys '+q['id'])
# Reconstruct normalized runtime WGSL from the actual Rust source assembly order.
# Source body closure is compared by function name; this cannot prove arithmetic equivalence.
def function_bodies(s, wgsl):
    s=uncomment(s); pat=r'\bfn\s+(\w+)\s*\(' if wgsl else r'(?m)^\w+\s+(\w+)\s*\('
    fs={}
    for m in re.finditer(pat,s):
        start=s.find('{',m.end()); check(start!=-1,'missing body '+m[1]);depth=0
        for i in range(start,len(s)):
            if s[i]=='{':depth+=1
            elif s[i]=='}':
                depth-=1
                if not depth:break
        check(depth==0,'unterminated body '+m[1]);fs[m[1]]=s[start:i+1]
    return fs
def closure(fs,entry):
    check(entry in fs,'missing source function '+entry); seen={entry}
    while True:
        more=seen|{name for name in fs if any(re.search(r'\b'+name+r'\s*\(',fs[x]) for x in seen)}
        if more==seen:return seen
        seen=more
flags=read('material_flags.rs'); flags=''.join(f'const {n}: u32 = {v}u;\n' for n,v in re.findall(r'^\s*(MATERIAL_\w+)\s*=\s*(0x[0-9a-fA-F]+);',flags,re.M))+'const MATERIAL_SURFACE_KIND_SHIFT: u32 = 8u;\n'
weather=lambda base:'\n'.join([base,flags+'\n'+read('foliage_wind.wgsl'),read('weather_surface.wgsl'),read('model_weather.wgsl'),read('legacy_model_blend.wgsl')])
def delete_decl(s,anchor):
    start=s.index(anchor); b=s.index('{',start);depth=0
    for i in range(b,len(s)):
        if s[i]=='{':depth+=1
        elif s[i]=='}':
            depth-=1
            if not depth:return s[:start]+s[i+1:]
    raise ValueError(anchor)
composed={}
for stem,group in [('md3',2),('ghoul2_skin',3)]:
    base=expand(stem+'.wgsl')
    bindings='\n'.join(f'@group({group}) @binding({b}) var{mode} {n}: {t};' for b,mode,n,t in [(0,'','glass_scene','texture_2d<f32>'),(1,'','glass_sampler','sampler'),(2,'','glass_depth','texture_2d<f32>'),(4,'<uniform>','glass_settings','GlassSettings'),(5,'','glass_edges','texture_2d<f32>'),(6,'','glass_mask','texture_2d<f32>'),(7,'','glass_background_scene','texture_2d<f32>')])
    normal='\n'.join([weather(base),bindings+'\n'+read('glass_common.wgsl'),read('predator_cloak.wgsl'),read('studio_lighting.wgsl') if 'studio_lights:' in base else ''])
    composed[stem]=normal;composed[stem+'_glass']=normal
    old='const LEGACY_ENCODED_BLEND: bool = false;';check(normal.count(old)==1,'encoded rewrite anchor '+stem)
    composed[stem+'_encoded']=normal.replace(old,'const LEGACY_ENCODED_BLEND: bool = true;')
    fixture=weather(base)+read('studio_lighting.wgsl')
    for anchor in ['@fragment\nfn fs_glass(', '@fragment fn fs_glass_mask(']:
        # Expansion preserves blank lines and include declarations; exact Rust anchor must exist.
        check(anchor in fixture,'fixture missing rewrite anchor '+stem+' '+anchor);fixture=delete_decl(fixture,anchor)
    if stem=='ghoul2_skin':
        check('shaded_color(input, tex)' in fixture,'fixture skin rewrite anchor');fixture=fixture.replace('shaded_color(input, tex)','fixture_color(input, tex)')
        fixture+='\nfn fixture_color(input: VertexOut, tex: vec4<f32>) -> vec4<f32> { let base = shaded_color(input,tex); let tint = skin_draws[input.draw_index].color; return vec4(base.rgb + tex.rgb*tint.rgb*model_brightness()*fixture_irradiance(input.world_position,input.normal),base.a); }\n'
    else:
        for before,after in [('struct VertexIn {','struct VertexIn {\n @location(7) fixture_raw: vec4<f32>,'),('struct VertexOut {','struct VertexOut {\n @location(8) fixture_raw: vec4<f32>,'),('output.color = input.color;','output.color = input.color;\n output.fixture_raw = input.fixture_raw;')]:
            check(before in fixture,'fixture MD3 rewrite anchor '+before);fixture=fixture.replace(before,after,1)
        check('lit_color(input.normal, input.world_position, tex) * input.color' in fixture,'fixture MD3 shading rewrite anchor');fixture=fixture.replace('lit_color(input.normal, input.world_position, tex) * input.color','fixture_color(input, tex)')
        fixture+='\nfn fixture_color(input: VertexOut, tex: vec4<f32>) -> vec4<f32> { let base = lit_color(input.normal,input.world_position,tex)*input.color; return vec4(base.rgb + tex.rgb*input.fixture_raw.rgb*bitcast<f32>(entity_lighting.values.y)*fixture_irradiance(input.world_position,input.normal),base.a); }\n'
    composed[stem+'_fixture']=fixture+read('renderer/models/fixture_lighting.wgsl').replace('FIXTURE_GROUP',str(group))
for stem in ('ghoul2_skin_compute','cloth_gpu','cloth_unified'):
    composed[stem]=expand(stem+'.wgsl') if stem!='cloth_unified' else read(stem+'.wgsl')
for stem in ('transfer','transfer_msaa','scene_resolve'):
    literal=re.search(r'const '+stem.upper()+r': &str = r#"(.*?)"#;',legacy,re.S)[1]
    composed[stem]=(read('legacy_model_blend.wgsl')+'\n' if stem!='scene_resolve' else '')+literal
for stem,wgsl in composed.items():
    fs=function_bodies(wgsl,True);sl=function_bodies((ROOT/(stem+'.slang')).read_text(),False)
    for stage,name in port_entries(stem):
        required=closure(fs,name)
        # HLSL/Slang syntax conversion expands WGSL built-ins and rewrites intrinsics, not named helper algorithms.
        missing=required-sl.keys();check(not missing,stem+'.'+name+' missing named helpers '+str(sorted(missing)))
print('Reconstructed 14 normalized source compositions; all recorded translated entry closures have every named reference helper.')
print(f"PASS: {len(J['sources'])} modules; {sum(e['status']=='ported' for e in E.values())} translated entry records; {sum(e.get('live',False) for e in E.values())} live; {len(routes)} route records; {len(recipes)} distinct live stage recipes.")
print('Static coverage/host contracts only; no compiler, reflection, GPU or numerical parity asserted.')
