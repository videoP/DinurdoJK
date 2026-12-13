#!/usr/bin/env python3
"""Source migration checks against Phase 6. Not a compiler or numerical test."""
import argparse, json, re, sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent))
from shared_sources import expand, blocks
from generate_recipe import generate, body
TOKEN=re.compile(r'\w+|[^\s]'); COMMENT=re.compile(r'//[^\n]*|/\*.*?\*/',re.S)
def tok(s): return TOKEN.findall(COMMENT.sub('',s))
def source(p): return expand(p).decode().replace('\r\n','\n')
def decompose(s):
    funcs={}; other=[]
    for chunk in blocks(s.encode()):
        b=chunk.decode(); clean=COMMENT.sub('',b).strip()
        m=re.match(r'(?:\[shader\("\w+"\)\]\s*)?\w+\s+(\w+)\s*\([^;{}]*?\)\s*(?::[^{}]+)?\s*([;{])',clean)
        if m: funcs.setdefault((m[1],m[2]),[]).append(b)
        else: other.extend(tok(b))
    return funcs,other

def compare(before,after,name):
    a,ao=decompose(before);b,bo=decompose(after); assert ao==bo,(name,'non-function declarations differ')
    changed={k for k in a.keys()|b.keys() if [tok(s) for s in a.get(k,[])] != [tok(s) for s in b.get(k,[])]}
    def check(key,expected):
        assert len(b[key])==1 and tok(b[key][0])==tok(expected),(name,key,'unexpected implementation')
    enhanced=name in {'full_encoded_public.slang','full_enhanced_public.slang','rt_enhanced_glass_public.slang','rt_enhanced_scalar_public.slang'}
    lean=name in {'full_lean_public.slang','full_generated_basic_public.slang','full_generated_enhanced_public.slang','rt_lean_glass_public.slang','rt_lean_scalar_public.slang'}
    if enhanced:
        expected={(n,k) for n in ('sample_cascade_shadow_legacy','sample_cascade_shadow_bevy') for k in (';','{')}|{('cascaded_shadow_visibility','{')}
        for n in ('sample_cascade_shadow_legacy','sample_cascade_shadow_bevy'):
            for k in (';','{'):
                v=a[n,k][0].replace('VertexOut input','float3 world_position').replace('input.world_position','world_position')
                if n.endswith('bevy') and k=='{':
                    v=v.replace('let offset_position = float4(world_position + normal_offset + depth_offset, 1.0);','').replace('mul(offset_position,','mul(float4(world_position + normal_offset + depth_offset, 1.0),')
                check((n,k),v)
        v=a['cascaded_shadow_visibility','{'][0]
        v=v.replace('if ((!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u)) {\n        return 1.0;\n    }\n    if ((shadow_settings.light_direction_enabled.w < 0.5))','if ((!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5))')
        v=v.replace('let camera_depth = max(', 'let world_position = input.world_position;\n    let camera_depth = max(',1).replace('input.world_position - camera.camera_pos_time.xyz','world_position - camera.camera_pos_time.xyz').replace('sample_cascade_shadow_bevy(input,','sample_cascade_shadow_bevy(world_position,').replace('sample_cascade_shadow_legacy(input,','sample_cascade_shadow_legacy(world_position,')
        check(('cascaded_shadow_visibility','{'),v)
    elif lean:
        expected={('legacy_fog_color_amount',';'),('legacy_fog_color_amount','{'),('legacy_separate_fog','{')}
        v=a['legacy_separate_fog','{'][0];i=v.index('    let fog_color = djk_select(')
        check(('legacy_separate_fog','{'),v[:i]+'return legacy_fog_color_amount(world_position);\n}')
        h='float4 legacy_fog_color_amount(float3 world_position) {\nlet has_map_fog = surface_fog.color_depth.a > 0.0;\nlet has_override = legacy_fog.values.y > 0.001;\nlet drawfog_mode = legacy_fog.values.w;\n'+v[i:]
        check(('legacy_fog_color_amount','{'),h);check(('legacy_fog_color_amount',';'),'float4 legacy_fog_color_amount(float3 world_position);')
    elif name=='full_fast_public.slang':
        expected={('generated_uv','{'),('material_tc_gen','{')}
        check(('generated_uv','{'),a['generated_uv','{'][0].replace('material.header.x','material_tc_gen()'))
        check(('material_tc_gen','{'),'uint material_tc_gen() { return material.header.x; }')
    else: expected=set()
    assert changed==expected,(name,changed^expected)
    entries=lambda s:re.findall(r'\[shader\("(?:vertex|fragment|compute)"\)\]\s+\w+\s+\w+\([^{}]*?\)\s*(?::[^{}]+)?\s*\{',s)
    assert [tok(v) for v in entries(before)]==[tok(v) for v in entries(after)],(name,'entry interface changed')
    # Host composition relies on verbatim anchor strings and a replacement span.
    # No new macro directives in live functions, no change to runtime splicer.
    clip='    var local_normalized = radial_normalized;\n    if ((has_map_fog && surface_fog.flags.x < 0.5)) {\n        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);\n    }'
    anchors=[clip,'float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs) {','float4 apply_legacy_fog(float4 color, float3 world_position) {','float4 legacy_separate_fog(float3 world_position)','return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));','result = apply_legacy_fog(result, input.world_ao.xyz);','float4 legacy_rgb_output(float4 color);','float local_brush_fog_distance(float3 world_position);','sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0))']
    for anchor in anchors: assert before.count(anchor)==after.count(anchor),(name,'host anchor count',anchor)
    if lean:
        assert after.index('float4 legacy_fog_color_amount(float3 world_position) {')>after.index('float4 apply_legacy_fog(float4 color, float3 world_position) {')
        assert 'legacy_fog_color_amount(world_position)' in after
    return len(changed),len(entries(after))

def generated(old,new):
    n=0
    for kind in ('basic','enhanced'):
        for tc in range(4):
            for k in range(7):
                for w in range(6):
                    recipe=json.loads((HERE/f'generated_{kind}_example.json').read_text());m=recipe['material'];m['tc_gen']=tc;m['vertex_recipe']['tc_mods']=[k,0,6,5];m['vertex_recipe']['stretch_funcs']=[w,0,w,0];m['vertex_recipe']['wave_funcs']=[w,w]
                    a,am=generate(old,recipe);b,bm=generate(new,recipe)
                    am.pop('sha256');bm.pop('sha256');assert am==bm
                    for fn in ('apply_tc_mods','generated_uv','vs_generated','fs_generated'):
                        assert tok(body(a,fn))==tok(body(b,fn)),(kind,tc,k,w,fn)
                    n+=1
    return n

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--baseline',type=Path,required=True);p.add_argument('--candidate',type=Path,default=HERE);p.add_argument('--skip-generated',action='store_true');args=p.parse_args()
    path=Path('crates/jka-client/src/shader_modules/slang/bsp')
    old=args.baseline/path if (args.baseline/path).is_dir() else args.baseline
    new=args.candidate/path if (args.candidate/path).is_dir() else args.candidate
    assert {f.name for f in old.glob('*.slang')}=={f.name for f in new.glob('*.slang')}
    count=entries=0
    for f in sorted(old.glob('*.slang')):
        c,e=compare(source(f),source(new/f.name),f.name);count+=c;entries+=e
        print(f'{f.name}: {c} reviewed declaration changes, {e} unchanged entry signatures')
    print(f'PASS: {len(list(old.glob("*.slang")))} templates; {count} reviewed declaration changes; {entries} entry signatures; all other declarations unchanged ignoring whitespace/comments.')
    if not args.skip_generated: print(f'PASS: {generated(source(old/"full_lean_public.slang"),source(new/"full_lean_public.slang"))} generated public recipe comparisons.')
if __name__=='__main__': main()
