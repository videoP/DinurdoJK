"""Recreate static Slang sources from the exact trusted source composition.
For private build pass --private-src /path/to/DinurdoJK-ninja/src; public
(stub) build is a different source identity. This is an offline authoring
utility, NOT a dependency of the renderer or a runtime translator.
"""
import argparse, json, hashlib, re
from pathlib import Path
from translate_bsp_source import translate, parse, helper_library, split
HERE=Path(__file__).resolve().parent

def compose(R,N,family,composition):
    def read(p): return (R/p).read_text()
    def inc(m):
        path,section=m[1].split('#'); return read('shader_modules/'+path).split('// @djk-section '+section+'\n',1)[1].split('// @djk-endsection',1)[0]
    fn={'enhanced':'bsp.wgsl','encoded':'bsp.wgsl','lean':'bsp_lean.wgsl','fast':'bsp_fast.wgsl'}[family]
    base=re.sub(r'^// @djk-include (.*)$',inc,read(fn),flags=re.M)
    if family=='encoded':
        base,n=re.subn(r'    // BEGIN OCEAN-ONLY FRAGMENT.*?    // END OCEAN-ONLY FRAGMENT','',base,flags=re.S);assert n==3
    flags='\n'.join(f'const {n}: u32 = {v}u;' for n,v in re.findall(r'^\s*(MATERIAL_\w+) = (0x[0-9a-fA-F]+);',read('material_flags.rs'),re.M))+'\nconst MATERIAL_SURFACE_KIND_SHIFT: u32 = 8u;\n'
    deformation=read('surface_deformation.wgsl')+'\n'+read('vanilla_water_wake.wgsl')
    if composition=='private':
        assert N is not None, 'private Ninja source required'
        deformation=deformation.replace('fn ninja_snow_vertex_offset(', 'fn ninja_snow_vertex_offset_stub(').replace('fn ninja_snow_material(', 'fn ninja_snow_material_stub(')+'\n'+(N/'snow_humpy1.wgsl').read_text()+'\n'+(N/'snow_composite.wgsl').read_text()+'\n'+read('ninja_snow_surface.wgsl')
    chunks=[base]
    if family!='fast':chunks += [read(f) for f in ('weather_surface.wgsl','weather_wake.wgsl','weather_surface_world.wgsl')]
    chunks += [flags,read('foliage_wind.wgsl'),deformation,read('sky_fractal.wgsl')]
    if family!='fast':chunks += [read('renderer/lighting/lightmap_sun.wgsl'),'fn lamp_raster_receiver_culling_safe() -> bool { return true; }',read('renderer/lighting/lightmap_local.wgsl'),read('renderer/lighting/shadow_coverage.wgsl')]
    return '\n'.join(chunks)

def layout_inventory(items,bindings):
    structs={x['name']:x for x in items if x['kind']=='struct'}
    def align_up(n,a):return (n+a-1)//a*a
    cache={}
    def layout(t):
        t=re.sub(r'\s+','',t)
        if t in ('f32','u32','i32','bool'):return {'alignment':4,'size':4}
        m=re.fullmatch(r'vec([234])<\w+>',t)
        if m:
            n=int(m[1]);return {'alignment':8 if n==2 else 16,'size':4*n}
        m=re.fullmatch(r'mat([234])x([234])<f32>',t)
        if m:
            c,r=map(int,m.groups());l=layout(f'vec{r}<f32>');stride=align_up(l['size'],l['alignment']);return {'alignment':l['alignment'],'size':c*stride,'column_stride':stride}
        if t.startswith('array<'):
            a=split(t[6:-1]);l=layout(a[0]);stride=align_up(l['size'],l['alignment']);return {'alignment':l['alignment'],'size':stride*int(a[1]) if len(a)==2 else None,'stride':stride,'element':l}
        if t in cache:return cache[t]
        s=structs[t];offset=0;max_align=1;fields={}
        for f in split(s['body']):
            name,ty=f.split(':',1);l=layout(ty);a=l['alignment'];max_align=max(max_align,a);offset=align_up(offset,a);fields[name.strip()]={'offset':offset,'type':ty.strip(),**l};
            if l['size'] is not None:offset+=l['size']
        cache[t]={'alignment':max_align,'size':align_up(offset,max_align),'fields':fields};return cache[t]
    for n,r in bindings.items():
        if r['slang_type'].startswith(('ConstantBuffer','StructuredBuffer')) or n=='coastal_surface':
            r['source_layout']=layout(r['wgsl_type'])
            if n=='coastal_surface':r['source_layout']['runtime_tail']='cells offset 16, stride 64; ByteAddressBuffer Load4 at 16 + 64*k'
    return cache

def regenerate(R,N,out,port,compositions):
    # This is a historical WGSL translation tool, not the authority for the
    # hand-maintained BSP surface family. Export into a scratch directory.
    destinations = [out] if 'public' in compositions else []
    if 'private' in compositions and N is not None:
        destinations.append(N / 'slang' / 'bsp')
    for directory in destinations:
        if any(b'djk_surface/bsp_surface_family.slang' in p.read_bytes() for p in directory.glob('*_*.slang')):
            raise ValueError(f"refusing to overwrite shared BSP surface templates in {directory}; use a scratch export")
    out.mkdir(exist_ok=True,parents=True);(out/'full_compat.slang').write_text(helper_library());modules={}
    for family in ('enhanced','lean','fast','encoded'):
        entries=[e['original_entry'] for e in port['entries'] if e['id'].split('.')[1]==('enhanced' if family=='encoded' else family)]
        if family=='encoded':entries=[e for e in entries if e.startswith('fs_')]
        for composition in compositions:
            src=compose(R,N,family,composition);s,meta=translate(src,entries,f'{family}_{composition}.wgsl')
            name=f'full_{family}_{composition}.slang'
            # Private compositions are written back into the private checkout.
            target=N/'slang'/'bsp' if composition=='private' else out
            target.mkdir(exist_ok=True,parents=True);(target/name).write_text(s)
            items=parse(src);by={x['name']:x for x in items};meta['uniform_and_storage_layouts']=layout_inventory(items,meta['bindings']);meta['composed_source_sha256']=hashlib.sha256(src.encode()).hexdigest();meta['slang_sha256']=hashlib.sha256(s.encode()).hexdigest();meta['all_original_overrides']={x['name']:x['head'] for x in items if x['kind']=='override'}
            # Conservative transitive source reachability before specialization; not reflected active bindings.
            meta['per_entry']={}
            for e in entries:
                reach=set();todo=[e]
                while todo:
                    n=todo.pop()
                    if n in reach:continue
                    reach.add(n);x=by[n];todo.extend(w for w in re.findall(r'\b\w+\b',x['head']+' '+x['body']) if w in by and w not in reach)
                meta['per_entry'][e]={'possible_bindings':sorted(reach&meta['bindings'].keys()),'possible_overrides':sorted(reach&meta['overrides'].keys()),'source_functions':sorted(w for w in reach if by[w]['kind']=='fn')}
            meta['delegated_stage_entries']=sorted(x['name'] for x in items if x['kind']=='fn' and ('@vertex' in x['attributes'] or '@fragment' in x['attributes']) and x['name'] not in entries)
            modules[name]=meta;print(name,len(meta['functions']),'functions',len(entries),'entry points')
    (out/'full_source_inventory.json').write_text(json.dumps(modules,indent=2)+'\n')
    return modules

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--client-src',type=Path,default=HERE.parents[2]);p.add_argument('--private-src',type=Path);p.add_argument('--out',type=Path,default=HERE);p.add_argument('--public-only',action='store_true');p.add_argument('--manifest',type=Path,default=HERE/'port.json');a=p.parse_args();regenerate(a.client_src,a.private_src,a.out,json.loads(a.manifest.read_text()),['public'] if a.public_only else ['private','public'])
