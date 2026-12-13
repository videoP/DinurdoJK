"""Structural/source-level checks, not a shader compiler or GPU test."""
import hashlib, itertools, json, re, subprocess, sys, tempfile
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from shared_sources import read_source
from generate_recipe import generate, body
from template_paths import slang
HERE=Path(__file__).resolve().parent
p=json.loads((HERE/'port.json').read_text());inv=json.loads((HERE/'full_source_inventory.json').read_text())
assert len(p['entries'])==61 and len({e['id'] for e in p['entries']})==61
assert all(e['status']=='ported' for e in p['entries'])
for name,m in inv.items():
    s=read_source(slang(name));assert hashlib.sha256(s.encode()).hexdigest()==m['slang_sha256'],name
    expected=set(m['entries']);actual=set(re.findall(r'\[shader\("(?:vertex|fragment)"\)\]\s+\w+\s+(\w+)\(',s));assert actual==expected,(name,actual^expected)
    assert not actual.intersection(m['delegated_stage_entries']),name
    assert not re.search(r'\b(?:bitcast<|vec[234]<|mat\dx\d<|arrayLength\(|array<)',s),name
    assert s.count('{')==s.count('}'),name
    if 'full_enhanced_' in name:
        assert m['uniform_and_storage_layouts']['Camera']['size']==288
        assert m['uniform_and_storage_layouts']['Material']['size']==416
        assert m['uniform_and_storage_layouts']['ClusterRecord']['size']==260
        assert m['uniform_and_storage_layouts']['PointLight']['size']==80
        assert m['bindings']['coastal_surface']['source_layout']['fields']['cells']['offset']==16
        assert m['bindings']['coastal_surface']['source_layout']['fields']['cells']['stride']==64
for e in p['entries']:
    s=read_source(slang(e['slang_source']));assert re.search(r'\b'+e['slang_entry']+r'\s*\(',s),e['id']
    for t in ('spirv','dxil'):
        x=e['targets'][t];assert x['arguments'][0]==e['slang_source'] and x['validation']=='blocked',e['id']
for kind,c in itertools.product(('basic','enhanced'),('private','public')):
    r=json.loads((HERE/f'generated_{kind}_example.json').read_text());template=read_source(slang(f'full_lean_{c}.slang'));s,m=generate(template,r)
    assert s==read_source(slang(f'full_generated_{kind}_{c}.slang'));assert m==json.loads((HERE/f'full_generated_{kind}_{c}.recipe.json').read_text()) or json.loads(json.dumps(m))==json.loads((HERE/f'full_generated_{kind}_{c}.recipe.json').read_text())
# Exercise all supported tcGen and tcMod opcodes, all six waveform functions,
# both source families and both snow compositions without enumerating combinatorial PSOs.
n=0
for kind,c,tc,k,w in itertools.product(('basic','enhanced'),('private','public'),range(4),range(7),range(6)):
    r=json.loads((HERE/f'generated_{kind}_example.json').read_text());r['material']['tc_gen']=tc;r['material']['vertex_recipe']['tc_mods']=[k,0,6,5];r['material']['vertex_recipe']['stretch_funcs']=[w,0,w,0];r['material']['vertex_recipe']['wave_funcs']=[w,w]
    template=read_source(slang(f'full_lean_{c}.slang'));s,m=generate(template,r)
    tc_body=body(s,'apply_tc_mods');assert 'for (' not in tc_body and 'kind ==' not in tc_body
    assert 'material.wave_funcs.x' not in s and 'material.wave_funcs.y' not in s
    assert 'vertex_wave_gens' in body(s,'vs_generated') and 'vertex_wave_gens' not in body(s,'fs_generated')
    assert m['fields'][0]==('uv','float2') and m['fields'][-1]==('wave_color','float4')
    n+=1
# Smoke-check the no-wave / no-extra-varying route and the enhanced surface id.
for kind in ('basic','enhanced'):
    r=json.loads((HERE/f'generated_{kind}_example.json').read_text());r['material']['flags']=0;r['material']['vertex_recipe']['tc_mods']=[0]*4
    if kind=='basic':r['variant']={k:False for k in r['variant']}
    s,m=generate(read_source(slang('full_lean_private.slang')),r)
    assert not m['wave_vertex_only'] and 'vertex_wave_gens' not in s
    if kind=='basic':assert m['fields']==[('uv','float2')]
    else:assert m['surface_id'] and 'legacy_dlight_surface_id' in body(s,'vs_generated')
print(f'PASS: 61 manifest route references; {len(inv)} static module inventories; 4 deterministic generated fixtures; {n} generated shape source checks plus 2 no-wave cases.')
print('No shader compilation, backend validation, rendering or performance measurement performed.')
