"""Static composition and optional offline SPIR-V validation; never builds/launches game.
Run --static-only locally or pass the pinned Slang 2026.8 and spirv-val paths.
Representative compile-time settings exercise each routed entry, not every PSO.
"""
import argparse
import json
import re
import struct
import subprocess
import tempfile
from pathlib import Path
from generate_runtime_rt import outputs, BSP

ENTRIES = ('fs_main', 'fs_main_legacy_fog', 'fs_additive_fused2',
           'fs_additive_fused3', 'fs_legacy_srgb_three_stage',
           'fs_legacy_dlight_pass', 'fs_legacy_fog_pass')
FLAGS = ['-emit-spirv-directly', '-fvk-use-entrypoint-name', '-fvk-use-gl-layout',
         '-matrix-layout-row-major', '-O2']
# Descriptor entry lists from initialize.rs, foliage.rs, ray_tracing.rs,
# rt_receiver.rs, rt_local_rate.rs, ocean/optics.rs and ocean.rs.
# Include unused layout slots: packing only active descriptors would be wrong.
def layout(enhanced, rt):
    groups = [range(5), range(37),
              [*range(15 if enhanced else 10), 16, 17],
              [*range(16), 17] if rt else range(8), range(3)]
    if enhanced:
        groups += [range(8), range(16)]
    return {(g, b): (g, i) for g, bindings in enumerate(groups)
            for i, b in enumerate(sorted(bindings))}

def bindings(text):
    result = {}
    for b, g, declaration in re.findall(r'\[\[vk::binding\((\d+),\s*(\d+)\)\]\]\s*([^;]+);', text):
        key = (int(g), int(b))
        assert key not in result, key
        result[key] = declaration
    return result

def static_check(path, generated):
    text = path.read_text()
    assert text == generated, f'{path}: regenerate first'
    assert not re.search(r'^\s*(#include|import\s)', text, re.M), path
    enhanced = '_enhanced_' in path.name
    glass = '_glass_' in path.name
    assert text.count('static const bool ENABLE_RAY_TRACED_SHADOWS = DJK_ENABLE_RAY_TRACED_SHADOWS;') == 1
    assert text.count('static const bool ENABLE_CSM_COVERAGE = DJK_ENABLE_CSM_COVERAGE;') == 1
    assert all(re.search(r'\[shader\("fragment"\)\]\s+\w+\s+'+entry+r'\(', text) for entry in ENTRIES)
    declared = bindings(text)
    assert set(declared) <= set(layout(enhanced, True)), set(declared)-set(layout(enhanced, True))
    base = BSP / ('full_' + ('enhanced' if enhanced else 'lean') + '_' + path.stem.split('_')[-1] + '.slang')
    ordinary = bindings(base.read_text())
    expected = set(ordinary) | {(3, b) for b in [*range(8, 16), 17]}
    if not glass:
        expected.remove((2, 17))
    assert set(declared) == expected, (path, set(declared)^expected)
    assert all(declared[k] == ordinary[k] for k in ordinary.keys() & declared.keys())
    assert 'RaytracingAccelerationStructure' in declared[3, 8]
    assert all('StructuredBuffer<' in declared[3, b] for b in range(9, 15))
    assert 'ConstantBuffer<RtShadowReceiverFlags>' in declared[3, 15]
    assert 'Texture2DArray<uint4>' in declared[3, 17]
    assert (2, 17) in declared if glass else (2, 17) not in declared
    assert ('rt_candidate_glass_throughput(' in text) == glass
    assert 'RayQuery<RAY_FLAG_NONE>' in text and 'rt_ris_update(' in text
    print('STATIC PASS', path.name, 'declared bindings:', {g: sorted(b for gg,b in declared if gg==g) for g in sorted({g for g,b in declared})})

def reflect_remap(blob, mapping, declared):
    words = list(struct.unpack('<'+'I'*(len(blob)//4), blob))
    assert words[0] == 0x07230203
    caps, decorations = set(), {}
    i = 5
    while i < len(words):
        count, op = words[i] >> 16, words[i] & 0xffff
        assert count and i+count <= len(words)
        if op == 17 and count == 2:  # OpCapability
            caps.add(words[i+1])
        elif op == 71 and count == 4 and words[i+2] in (33,34):  # OpDecorate
            decorations.setdefault(words[i+1], {})[words[i+2]] = i+3
        i += count
    active = []
    for pair in decorations.values():
        assert set(pair) == {33,34}, pair
        key = (words[pair[34]], words[pair[33]])
        assert key in declared and key in mapping, key
        physical = mapping[key]
        words[pair[34]], words[pair[33]] = physical
        active.append({'logical':key, 'physical':physical, 'declaration':declared[key]})
    assert len({tuple(r['logical']) for r in active}) == len(active)
    return struct.pack('<'+'I'*len(words), *words), caps, active, words[1]

def run(args):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True, text=True)

def compile_one(args, path, entry, defines, rt, directory):
    enhanced = '_enhanced_' in path.name
    source = path.read_text()
    # Non-RT files use one ordinary include, exactly as runtime flattening does.
    source = source.replace('#include "full_compat.slang"', (BSP/'full_compat.slang').read_text())
    stem = path.stem + '-' + entry + '-' + str(len(list(directory.glob('*.spv'))))
    shader, binary = directory/(stem+'.slang'), directory/(stem+'.spv')
    reflection = directory/(stem+'.json')
    shader.write_text(source)
    profile, env = ('spirv_1_4','vulkan1.2') if rt else ('spirv_1_3','vulkan1.1')
    declared = bindings(source)
    overrides = set(re.findall(r'^static const \w+ (\w+) = DJK_\1;', source, re.M))
    cmd = [args.slangc, shader, '-entry', entry, '-stage','fragment','-target','spirv',
           '-profile',profile,*FLAGS,'-reflection-json',reflection,'-o',binary]
    cmd += ['-DDJK_'+name+'='+value for name,value in defines.items() if name in overrides]
    run(cmd)
    run([args.spirv_val,'--target-env',env,binary])
    remapped,caps,active,version = reflect_remap(binary.read_bytes(),layout(enhanced,rt),declared)
    binary.write_bytes(remapped)
    run([args.spirv_val,'--target-env',env,binary])
    ray_query = 4472 in caps  # SpvCapabilityRayQueryKHR
    assert not ray_query or rt, (path, entry)
    assert version <= (0x10400 if rt else 0x10300), (path, version)
    if rt and entry in ('fs_main','fs_main_legacy_fog'):
        assert ray_query and any(r['logical']==(3,8) for r in active), (path, entry, 'RT path optimized away')
    result = dict(source=path.name,entry=entry,defines=defines,profile=profile,
                  ray_query=ray_query,bindings=active)
    print('SPIR-V PASS', path.name, entry, defines, 'ray_query=',ray_query)
    return result

if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--static-only',action='store_true')
    p.add_argument('--slangc');p.add_argument('--spirv-val');p.add_argument('--report',type=Path)
    args=p.parse_args()
    sources=list(outputs())
    for path, text in sources: static_check(path,text)
    if args.static_only:
        print('Static declarations/composition only; no shader compilation or SPIR-V validation.')
        raise SystemExit(0)
    if not args.slangc or not args.spirv_val or not args.report:
        p.error('provide --slangc, --spirv-val, and --report, or --static-only')
    version=run([args.slangc,'-version'])
    assert '2026.8' in version.stdout+version.stderr, 'pinned compiler required'
    records=[]; errors=[]
    with tempfile.TemporaryDirectory(prefix='djk-rt-offline-') as d:
        directory=Path(d)
        for path,_ in sources:
            enhanced='_enhanced_' in path.name
            primary={'ENABLE_RAY_TRACED_SHADOWS':'true','ENABLE_LOCAL_SHADOWS':'true',
                     'ENABLE_CASCADED_SHADOWS':'true','ENABLE_CSM_COVERAGE':'true',
                     'ENABLE_POINT_LIGHTS' if enhanced else 'ENABLE_CLUSTERED_LITE_DLIGHTS':'true',
                     'ENABLE_PBR':'true' if enhanced else 'false','ENABLE_ALPHA_TEST':'true'}
            cases=[(entry,primary,True) for entry in ENTRIES]
            cases += [('fs_main',dict(primary,ENABLE_CSM_COVERAGE='false',ENABLE_PBR='false'),True)]
            base=BSP/('full_'+('enhanced' if enhanced else 'lean')+'_'+path.stem.split('_')[-1]+'.slang')
            for shader, entry,defines,rt in [(path,*case) for case in cases]+([(base,'fs_main',{},False),(base,'fs_legacy_fog_pass',{},False)] if '_scalar_' in path.name else []):
                try: records.append(compile_one(args,shader,entry,defines,rt,directory))
                except (AssertionError,subprocess.CalledProcessError,ValueError) as e:
                    error={'source':shader.name,'entry':entry,'defines':defines,'error':str(e),'stderr':getattr(e,'stderr',None)}
                    errors.append(error); print('FAIL',error)
        args.report.write_text(json.dumps({'validated':records,'errors':errors},indent=2))
    raise SystemExit(bool(errors))
