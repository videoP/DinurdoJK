"""Compose WP03 source deltas into a flattened WP01/WP02 Slang consumer.
Requires original WGSL identifiers/struct fields and the consumer's weather,
foliage, material, sky and studio helpers. WP01 world sources use row-represented
matrices; WP02 MD3 uses column-major matrices. Compile with the base's layout.
Output is a candidate.
"""
import argparse, re
from pathlib import Path
G=Path(__file__).resolve().parent/'generated'
def load(name):
    return re.sub(r'^#include "([^"]+)"\s*$',lambda m:load(m[1]),(G/name).read_text(),flags=re.M)
def end_brace(s,i):
    depth=0
    for j in range(i,len(s)):
        if s[j]=='{': depth+=1
        elif s[j]=='}':
            depth-=1
            if depth==0:return j+1
    raise ValueError('unbalanced declaration')
def cut(s,name,kind='function',required=True):
    prefix=r'(?m)^[ \t]*(?:\[shader\("[^"]+"\)\]\s*)?(?:\[\[.*?\]\]\s*)*'
    pat=prefix+(r'struct\s+' if kind=='struct' else r'\w+\s+')+re.escape(name)+(r'\s*\{' if kind=='struct' else r'\s*\([^;{}]*\)\s*(?::\s*\w+)?\s*\{')
    matches=list(re.finditer(pat,s))
    if not matches and not required:return s
    if len(matches)!=1:raise ValueError(f'{name}: expected one declaration, got {len(matches)}')
    m=matches[0];end=end_brace(s,m.end()-1)
    if kind=='struct' and s[end:end+1]==';':end+=1
    return s[:m.start()]+s[end:]
def names(s):return re.findall(r'(?m)^\w+\s+(\w+)\s*\([^;{}]*\)\s*(?::\s*\w+)?\s*\{',s)
def constant(s,name,value):
    pat=r'(?m)^\s*(?:\[\[[^\n]*\]\]\s*)?(?:static\s+)?const\s+bool\s+'+name+r'\s*=\s*[^;]+;'
    s,n=re.subn(pat,'static const bool '+name+' = '+str(bool(value)).lower()+';',s)
    if n>1:raise ValueError('duplicate '+name)
    if n==0:s='static const bool '+name+' = '+str(bool(value)).lower()+';\n'+s
    return s
def compose(base,family,glass,rt=True,map_lights=False,csm=False,runtime_overrides=False):
    if re.search(r'^\s*(?:#include|import\s)',base,re.M):raise ValueError('flatten consumer modules/includes first')
    suffix='glass' if glass else 'scalar'
    s=base
    if family=='model':
        if not rt:raise ValueError('ordinary model is WP02, no WP03 composition required')
        for typ,loc in [('VertexIn',7),('VertexOut',8)]:
            m=re.search(r'\bstruct\s+'+typ+r'\s*\{',s)
            if not m:raise ValueError('missing '+typ)
            end=end_brace(s,m.end()-1)-1
            fields = s[m.end():end]
            if typ == 'VertexIn' and not re.search(r'\bdepth_hack\s*:', fields):
                raise ValueError('the RT model route requires the MD3 vertex interface')
            if 'raw_color' in fields:raise ValueError('base already RT transformed')
            s=s[:end]+f'    [[vk::location({loc})]] float4 raw_color : TEXCOORD{loc};\n'+s[end:]
        for n in ['vs_main','fs_main','masked_color','fs_mask','fs_glass','fs_glass_mask']:
            s=cut(s,n,required=n not in ['fs_glass','fs_glass_mask'])
        s=constant(s,'ENABLE_MAP_LIGHT_SIMULATION',map_lights)
        # The ordinary MD3 module doesn't consume these material flags. The
        # RT alpha tests use the same constants as the standalone RT consumer.
        donor = load('rt_local_rate_base.slang')
        for flag in ('MATERIAL_FLAG_ALPHA_VERTEX', 'MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX'):
            declaration = re.search(r'^static const uint ' + flag + r'\s*=.*?;', donor, re.M)
            if not declaration:
                raise ValueError('missing RT material flag ' + flag)
            if not re.search(r'^static const uint ' + flag + r'\s*=', s, re.M):
                s += '\n' + declaration[0]
        s+='\n'+load(f'rt_model_{suffix}.slang')+'\n'+load('rt_model_entries.slang')
        return s
    if family not in ['full','lean']:raise ValueError(family)
    if runtime_overrides:
        if 'static const bool ENABLE_CSM_COVERAGE = DJK_ENABLE_CSM_COVERAGE;' not in s:
            raise ValueError('runtime CSM override missing from consumer')
    else:
        s=constant(s,'ENABLE_CSM_COVERAGE',csm)
    for file in ['lightmap_sun.slang','lightmap_local.slang','shadow_coverage.slang']:
        block=load(file)
        for n in names(block):s=cut(s,n,required=False)
        if file == 'lightmap_sun.slang' and 'WGSL column vectors represented as Slang rows' in base:
            block = '#define DJK_WP03_ROW_REPRESENTED_WORLD_MATRICES\n' + block
            block += '\n#undef DJK_WP03_ROW_REPRESENTED_WORLD_MATRICES\n'
        s+='\n'+block
    s=cut(s,'lamp_raster_receiver_culling_safe',required=False)+'\nbool lamp_raster_receiver_culling_safe() { return true; }\n'
    s+='\n'+load('generated_abi.slang')
    if not rt:return s
    if runtime_overrides:
        if re.search(r'\bconst\s+bool\s+ENABLE_RAY_TRACED_SHADOWS\b',s):
            raise ValueError('consumer already declares RT override')
        s += '\n#ifndef DJK_ENABLE_RAY_TRACED_SHADOWS\n#define DJK_ENABLE_RAY_TRACED_SHADOWS false\n#endif\nstatic const bool ENABLE_RAY_TRACED_SHADOWS = DJK_ENABLE_RAY_TRACED_SHADOWS;\n'
    else:
        s=constant(s,'ENABLE_RAY_TRACED_SHADOWS',True)
    for required in ['cascaded_shadow_visibility','local_light_shadow_visibility']:
        if not re.search(r'\b'+required+r'\s*\(',s):raise ValueError('missing '+required)
    if not glass:
        for n in ['RasterGlassTriangle','RasterGlassSlot']:s=cut(s,n,'struct')
        s=cut(s,'raster_glass_throughput')
        for name in ('raster_sun_glass_throughput', 'djk_length_raster_glass_slots'):
            s=cut(s,name,required=False)
        s=re.sub(r'(?m)^\w+\s+raster_(?:sun_)?glass_throughput\([^;{}]*\);\s*$', '', s)
        s,n=re.subn(r'(?m)^.*\braster_glass_slots\s*(?::[^;]+)?;\s*$', '',s)
        if n!=1:raise ValueError('missing/duplicate raster glass binding')
    for file in [f'rt_world_{family}_loops.slang',f'rt_world_{family}_{suffix}_receivers.slang']:
        block=load(file)
        for n in names(block):s=cut(s,n)
        s+='\n'+block
    return s+'\n'+load('rt_bindings_g3.slang')+'\n'+load(f'rt_core_{suffix}.slang')+'\n'+load('rt_receiver_shared.slang')
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--base',type=Path,required=True);p.add_argument('--family',choices=['full','lean','model'],required=True);p.add_argument('--glass',type=int,choices=[0,1],required=True);p.add_argument('--rt',type=int,choices=[0,1],default=1);p.add_argument('--map-lights',type=int,choices=[0,1],default=0);p.add_argument('--csm-coverage',type=int,choices=[0,1],default=0);p.add_argument('--out',type=Path,required=True);a=p.parse_args();a.out.write_text(compose(a.base.read_text(),a.family,a.glass,a.rt,a.map_lights,a.csm_coverage))
