#!/usr/bin/env python3
"""Offline composition candidates. Source assembly before translation; no GPU/compiler."""
import wp4_translate as t
from wp4_translate import read,convert,ROOT,OUT,Z,close
import re,json,hashlib, pathlib, itertools
B='crates/blue-water-gpu/src/'; W='crates/jka-water/src/river/'; R='crates/jka-river/src/'; J='crates/jka-client-core/src/'; N='DinurdoJK-ninja/src/'; V='vendor/blue-water-sea-and-sky/ocean/shaders/'
cat=json.loads((OUT/'source_catalog.json').read_text()); entries=json.loads((OUT/'port.json').read_text())['entries']; dest=OUT/'composed';dest.mkdir(exist_ok=True); results={};fail={}; modules={}
for p in ROOT.rglob('*.wgsl'):
 s=p.read_text();m=re.search(r'(?m)^#define_import_path\s+(\S+)',s)
 if m:modules[m[1]]=str(p.relative_to(ROOT))
def join(*paths):return '\n'.join(read(p) for p in paths)
def raw(s,name):
 m=re.search(r'\b'+name+r'\s*:\s*&str\s*=\s*r(\#*)"(.*?)"\1\s*;',s,re.S)
 if not m:raise ValueError('missing raw '+name)
 return m[2]
def replace(s,a,b):
 if a not in s:raise ValueError('anchor '+a[:100])
 return s.replace(a,b)
def span(s,a,b,c):
 i=s.index(a);j=s.index(b,i);return s[:i]+c+s[j:]
def preprocess(s,defs):
 out=[]; stack=[];active=True
 for l in s.splitlines():
  m=re.match(r'\s*#(ifdef|ifndef|else|endif)\b\s*(\w+)?',l)
  if m:
   op,key=m.groups()
   if op in ('ifdef','ifndef'):
    yes=(key in defs) == (op=='ifdef');stack.append((active,yes));active=active and yes
   elif op=='else':parent,yes=stack[-1];active=parent and not yes
   else:active=stack.pop()[0]
  elif active:out.append(re.sub(r'(?<!\w)#([A-Z][A-Z0-9_]+)',lambda m:str(defs.get(m[1],m[0])).lower(),l))
 if stack:raise ValueError('unclosed shader conditional')
 return '\n'.join(out)+'\n'
def expand(s,defs):
 emitted={}; provenance=[]
 def go(text,key=None):
  text=preprocess(text,defs); imports=list(re.finditer(r'(?m)^[ \t]*#import[ \t]+([^\n]+)',text));aliases={};qualified={}
  for m in imports:
   spec=m[1].strip(); brace=re.fullmatch(r'([\w:]+)::\{([^}]+)\}',spec); mod_alias=None
   if brace:mod=brace[1];names=[x.strip() for x in brace[2].split(',') if x.strip()]
   else:
    p=spec.split(' as '); path=p[0]
    if path in modules:mod=path;mod_alias=p[-1] if len(p)>1 else path.split('::')[-1];names=[]
    else:mod,name=path.rsplit('::',1);names=[name+(' as '+p[-1] if len(p)>1 else '')]
   if mod not in modules:raise ValueError('missing module '+mod)
   if mod not in emitted:
    emitted[mod]=None;body,symbols=go(read(modules[mod]),mod);emitted[mod]=(body,symbols);provenance.append(modules[mod])
   symbols=emitted[mod][1]
   if mod_alias:
    for n,v in symbols.items():qualified[mod_alias+'::'+n]=v
   for n in names:
    a=n.split(' as '); aliases[a[-1]]=symbols.get(a[0],a[0]);
  for m in reversed(imports):text=text[:m.start()]+ '\n'+text[m.end():]
  text=re.sub(r'(?m)^\s*#define_import_path[^\n]*','',text)
  for n,v in qualified.items():text=re.sub(r'(?<![\w:])'+re.escape(n)+r'\b',v,text)
  # Prefix imported declarations, not struct-member accesses. Root keeps public entry names.
  syms={}
  if key:
   for m in re.finditer(r'(?m)^(?:(?:@\w+\([^\n]*?\)[ \t]*)+)?(?:fn|struct|const|override|alias|var(?:<[^>]+>)?)\s+(\w+)',text):
    n=m[1];syms[n]='wp_'+key.replace('::','_')+'_'+n
  names={**aliases,**syms}
  if names:
   symbol = r'(?<![\w.])(?:' + '|'.join(map(re.escape, sorted(names, key=len, reverse=True))) + r')\b'
   # Rename types in structs while leaving field declarations and accesses alone.
   def rename(m): return names[m[0]]
   parts = re.split(r'(\bstruct\s+\w+\s*\{[^}]*\})', text)
   for i, part in enumerate(parts):
    if i % 2:
     header, fields = part.split('{', 1)
     parts[i] = re.sub(symbol, rename, header) + '{' + re.sub(symbol + r'(?!\s*:)', rename, fields)
    else:
     parts[i] = re.sub(symbol, rename, part)
   text = ''.join(parts)
  return text,syms
 body,_=go(s);return '\n'.join(v[0] for v in reversed(list(emitted.values())) if v)+ '\n'+body,provenance

def emit(name,src,origins,defs=None,notes='',exact=True):
 defs=defs or {};path='composed/'+name+'.slang'
 try:
  if '#import' in src or '#ifdef' in src or '#ifndef' in src or re.search(r'#[A-Z][A-Z0-9_]+',src):src,imports=expand(src,defs)
  else:imports=[]
  body,meta=convert(src,src);(OUT/path).write_text('// WP04 source candidate, offline assembled before translation.\n// '+notes+'\n#include "../translated/wp04_compat.slang"\n'+body)
  meta.update({'slang_source':path,'original_sources':origins,'import_sources':imports,'shader_defs':defs,'assembly_note':notes,'exact_host_assembly':exact,'entry_points':re.findall(r'@(compute|vertex|fragment)(?:\s+@\w+(?:\([^)]*\))?)*\s+fn\s+(\w+)',src),'source_sha256':hashlib.sha256(src.encode()).hexdigest()});results[name]=meta
 except Exception as e:fail[name]=str(e);__import__("traceback").print_exc()
def group(name,paths,defs=None,notes='Exact concatenation',exact=True):emit(name,join(*paths),paths,defs,notes,exact)
def tryrun(name,f):
 try:f()
 except Exception as e:fail[name]=str(e);__import__("traceback").print_exc()
# Seven exact shallow-water source compositions.
for mode,layout in itertools.product(('full','lean','packed'),('slots','worklist')):
 paths=[W+'shallow.wgsl',W+'shallow_storage_'+mode+'.wgsl']+([W+'normal_codec.wgsl'] if mode=='packed' else [])+[W+'shallow_sparse.wgsl',W+'shallow_sparse_'+layout+'.wgsl']+([W+'shallow_sparse_shared.wgsl'] if mode!='full' else [])
 group('river_shallow_'+mode+'_'+layout,paths,notes='river/mod.rs sparse storage and dispatch composition')
group('river_shallow_dense',[W+'shallow.wgsl',W+'shallow_storage_full.wgsl',W+'shallow_dense.wgsl'])
for stage,file in [('TILES','river_tiles.wgsl'),('SCHEDULE','river_tile_schedule.wgsl')]:
 for mode in ('NATIVE','LEAN','PACKED'):
  pre=raw(read(R+'river_storage.rs'),stage+'_'+mode);paths=([W+'normal_codec.wgsl'] if mode=='PACKED' and stage=='TILES' else [])+[R+file]
  emit('river_'+stage.lower()+'_'+mode.lower(),pre+'\n'+join(*paths),[R+'river_storage.rs']+paths,notes='Storage-specific prelude from river_storage.rs')
# Actual Rust-generated inline shaders.
for file,const,name in [('blue_water.rs','CONVERT','native_convert'),('wake_foam.rs','SHADER','wake_foam'),('ninja_coast_dump.rs','SHADER','ninja_coast_dump'),('eye_wave.rs','SHADER','eye_wave')]:
 p=J+'ocean/'+file;tryrun(name,lambda p=p,const=const,name=name:emit(name,raw(read(p),const),[p],notes='Extracted Rust raw string '+const))
for samples in (1,2,4,8):
 d='multisampled_2d' if samples>1 else '2d';decl=f'@group(0) @binding(0) var color_in: texture_{d}<f32>;\n@group(0) @binding(1) var depth_in: texture_depth_{d};'
 r=f'var nearest = 0.0; var sample = 0; for (var i = 0; i < {samples}; i += 1) {{ let d = textureLoad(depth_in,p,i); if d > nearest {{ nearest=d; sample=i; }} }} return Output(textureLoad(color_in,p,sample),nearest);' if samples>1 else 'return Output(textureLoad(color_in,p,0),textureLoad(depth_in,p,0));'
 rd=f'var nearest=0.0; for (var i=0; i<{samples};i+=1) {{ nearest=max(nearest,textureLoad(depth_in,p,i)); }} return nearest;' if samples>1 else 'return textureLoad(depth_in,p,0);'
 src=decl+'''\nstruct Output { @location(0) color: vec4<f32>, @builtin(frag_depth) depth:f32 }
 @vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {let p=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));return vec4<f32>(p[i],0.0,1.0);}
 @fragment fn fragment(@builtin(position) position:vec4<f32>)->Output {let p=vec2<i32>(position.xy);'''+r+'}\n @fragment fn fragment_depth(@builtin(position) position:vec4<f32>)->@builtin(frag_depth) f32 {let p=vec2<i32>(position.xy);'+rd+'}'
 emit('scene_copy_msaa_'+str(samples),src,[B+'scene_copy.rs'],notes='Sample count statically expanded; nearest reversed-depth sample and matching color')
# Private provider concatenations, explicit storage precision variants.
for p in ('advection','clear','divergence','pressure','painter','composite','export_painter','export_composite','export_pressure','hash_grid','coast_capture','river_capture','river_distance','coast_whitewater_sim'):
 if p=='river_distance':parts=[N+p+'.wgsl']
 elif p=='river_capture':parts=[N+'grid.wgsl',N+'river_inputs.wgsl',N+p+'.wgsl']
 elif p=='coast_whitewater_sim':parts=[N+'coast_whitewater_common.wgsl',N+p+'.wgsl']
 else:parts=[N+'grid.wgsl',N+'helpers.wgsl']+([N+'engine_noise.wgsl'] if p=='composite' else [])+[N+p+'.wgsl']
 try:
  src=join(*parts)
  for fmt in (('rgba16float','rgba32float') if '__NINJA_STORAGE__' in src else ('fixed',)):
   emit('ninja_'+p+'_'+fmt,src.replace('__NINJA_STORAGE__',fmt),parts,notes='Private provider source/precision composition',exact=p not in ('hash_grid','advection','clear','divergence','pressure'))
 except Exception as e:fail['ninja_'+p]=str(e)
crest=[B+'crest_math.wgsl',B+'crest_control.wgsl']; boundary=B+'surface_boundary.wgsl'
group('waterline_marker',[B+'waterline_marker.wgsl',boundary]+crest+[B+'hybrid_gerstner.wgsl'],{'CASCADES':3})
group('eye_height',[B+'eye_height.wgsl']+crest,{'CASCADES':3})
for kind in ('ocean','coast'):
 paths=[B+'ninja_'+kind+'_capture.wgsl',B+'ninja_capture_crest.wgsl']+crest+[N+'river_material.wgsl',N+kind+'_material.wgsl']+([N+'coast_whitewater_common.wgsl'] if kind=='coast' else [])+[boundary]
 group('ninja_'+kind+'_capture',paths,{'CASCADES':3})
# Upstream under-water pass replacements taken directly from host.
def underwater():
 p=V+'underwater_probe.wgsl';src=read(p);src=replace(src,'let depth = height_at(ray.start.xz) + wake_height(ray.start.xz) - ray.start.y;','let depth = select(-1.0, height_at(ray.start.xz) + wake_height(ray.start.xz) - ray.start.y, jka_water_column_contains(ray.start));');src=replace(src,'vec4<f32>(depth, height_at(eye.xz) - eye.y, 0.0, 1.0)','vec4<f32>(depth, select(-1.0, height_at(eye.xz) - eye.y, jka_water_column_contains(eye)), 0.0, 1.0)');emit('underwater_probe',src+'\n'+read(boundary),[p,boundary],{'CASCADES':3})
 p=V+'underwater.wgsl';src=read(p);src=replace(src,'return -near * far / (depth * (far - near) + near);','return select(-near * far / (depth * (far - near) + near), -10000.0, depth <= 0.0);');src=replace(src,'let distance = max(farthest / ray.view.z - ray.to_near, 0.0) * clarity;','let distance = min(max(farthest / ray.view.z - ray.to_near, 0.0), textureLoad(jka_water_distance, pixel, 0).r) * clarity;');src=replace(src,'let film = waterline * MENISCUS_TINT;','let path = textureLoad(jka_water_distance, vec2<i32>(position.xy), 0).r;\nlet film = select(0.0, waterline * MENISCUS_TINT, path > 0.0);');emit('underwater_composite',src+'\n@group(1) @binding(4) var jka_water_distance: texture_2d<f32>;',[p],{'CASCADES':3})
 p=V+'underwater_motes.wgsl';src=replace(read(p),'let shown = smoothstep(NEAR.x, NEAR.y, range)','let pixel = clamp(vec2<i32>(uv * camera.viewport.xy), vec2<i32>(0), vec2<i32>(camera.viewport.xy) - 1);\nlet bounded = select(0.0, step(range, textureLoad(jka_water_distance, pixel, 0).r), jka_water_column_contains(world));\nlet shown = bounded * smoothstep(NEAR.x, NEAR.y, range)');emit('underwater_motes',src+'\n@group(1) @binding(4) var jka_water_distance: texture_2d<f32>;\n'+read(boundary),[p,boundary],{'CASCADES':3})
tryrun('underwater',underwater)
# Explicit runtime-generated optical capture and receiver-only variants.
def optics():
 p=J+'ocean/optics.rs';s=read(p); b=read(J+'bsp.wgsl');
 for m in re.finditer(r'// @djk-include ([^#\n]+)#([^\n]+)',b):
  section=read(J+'shader_modules/'+m[1]);i=section.find('struct OceanRenderSettings {');
  if i>=0:b=section;break
 i=b.index('struct OceanRenderSettings {');o=b[i:b.index('};',i)+2];caps=re.findall(r'r#"(.*?)"#',s[s.index('pub fn shader_source(msaa'):],re.S)[:2];
 for ms in (False,True):
  d='multisampled_2d' if ms else '2d';src=read(J+'ocean_optics.wgsl').replace('// OCEAN_STRUCT',o).replace('COLOR_DECLARATION',f'@group(0) @binding(0) var scene_color: texture_{d}<f32>;').replace('DEPTH_DECLARATION',f'@group(0) @binding(2) var scene_depth: texture_depth_{d};').replace('CAPTURE_BODY',caps[0 if ms else 1]);
  for hybrid,fog in itertools.product((False,True),repeat=2):
   x=src
   for key,val in [('JKA_HYBRID_WAVE',hybrid),('JKA_SUBMERGED_FOG',fog)]:x=re.sub(r'(const '+key+r'\s*:\s*bool\s*=\s*)(true|false)',lambda m:m[1]+str(val).lower(),x)
   n=f'optics_ms{int(ms)}_hybrid{int(hybrid)}_fog{int(fog)}';emit(n,x,[J+'ocean_optics.wgsl',p],notes='MSAA, Hybrid and fog source specialization')
   y=span(x,'        let candidate = interval(','        let receiver_margin','');y=span(y,'    if (depth > 0.0) {\n        add_sky_ocean_spans(delta);','    // Optional low-cost wave-curvature caustics.','');y=span(y,'    // BlueWater applies its own column absorption.','    var out: OpticalSample;','    let receiver_color = vec4<f32>(color, 1.0);\n');y=replace(y,'out.water_distance = ray_length * water_fraction;','out.water_distance = 0.0;');y+='\n@fragment fn fs_capture_receiver_only(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return capture_pixel(p).receiver; }';emit(n+'_receiver',y,[J+'ocean_optics.wgsl',p],notes='Receiver-only host source cuts')
tryrun('optics',optics)
def foam():
 p=R+'river_foam.rs';s=read(p);r=re.search(r'pub\(crate\) fn block_stage.*?r#"(.*?)"#',s,re.S)[1];block=re.search(r'const BLOCK\s*:\s*u32\s*=\s*(\d+)',read(R+'river_blocks.rs'))[1];r=r.replace('{block}',block).replace('{{','{').replace('}}','}');parts=[W+'foam_field.wgsl',W+'foam_field_stage.wgsl'];emit('river_foam_blocks',join(*parts)+'\n'+r,parts+[p]);group('river_foam',parts)
tryrun('foam',foam)
# Lake host vertex + actual material, both wake-provider variants.
def lake():
 p=V+'lake.wgsl';s=read(p).split('@fragment\nfn fragment(')[0];s=replace(s,'    photo_haze: vec4<f32>,','    photo_haze: vec4<f32>,\n'+'\n'.join('    '+n+': '+('array<vec4<f32>, 10>' if n=='frames' else 'vec4<f32>')+',' for n in 'frames clipmap deformation tint reflection base_color appearance transmission shallow_color deep_color ripples underwater_fog underwater'.split()));s=replace(s,'let world = vec3<f32>(input.position.x + lake.offset.x, input.position.y, input.position.z + lake.offset.y);','let world = jka_lake_world(input);');s=replace(s,'camera.view_projection * vec4<f32>(pulled, 1.0)','jka_lake_project(drawn)');i=s.index('fn mask_led(');j=s.index('\n}',i)+2;s=s[:i]+'fn mask_led(distance: f32) -> f32 { return 0.0; }'+s[j:]
 parts=[B+'lake_deformation.wgsl',B+'underwater_optics.wgsl'];tail=[B+'lake_shared.wgsl',B+'source_water.wgsl',boundary]
 for enabled in (False,True):
  if enabled:wake=join(N+'river_material.wgsl',N+'lake_wake.wgsl')
  else:
   m=re.search(r'const NINJA_LAKE_WAKE_OFF\s*:\s*&str\s*=\s*(r?)(#*)"(.*?)"\2\s*;',read(B+'lakes.rs'),re.S);wake=m[3]
   if not m[1]:wake=wake.replace('\\n','\n').replace('\\"','"')
  emit('source_lake_wake_'+str(int(enabled)),s+'\n'+join(*parts)+'\n'+wake+'\n'+join(*tail),[p,B+'lakes.rs']+parts+tail+([N+'river_material.wgsl',N+'lake_wake.wgsl'] if enabled else []),{'LAKE_HIGH':True})
tryrun('lake',lake)
# Remaining source declarations. These are candidates, not falsely labeled exact live assemblies.
for p in sorted({e['original_source'] for e in entries if e['original_source'].endswith('.wgsl') and e.get('translation_fragment')}):
 if p.startswith(N):continue
 src=read(p);name='direct_'+p.replace('/','__').removesuffix('.wgsl');
 if p==J+'bsp.wgsl':continue
 if '#import' in src or re.search(r'#[A-Z][A-Z0-9_]+',src):
  emit(name,src,[p],{'CASCADES':3,'REFLECTION_STEPS':16,'LAKE_HIGH':True},notes='Dependency-expanded declaration candidate; not exact live host composition',exact=False)
 elif p in cat:
  emit(name,src,[p],notes='Direct declaration candidate; host composition must be matched',exact=False)
exec(compile((pathlib.Path(__file__).parent/'wp4_extra.py').read_text(), 'wp4_extra.py', 'exec'))
exec(compile((pathlib.Path(__file__).parent/'wp4_native_variants.py').read_text(), 'wp4_native_variants.py', 'exec'))
(OUT/'composition_catalog.json').write_text(json.dumps(results,indent=2)+'\n');(OUT/'composition_errors.json').write_text(json.dumps(fail,indent=2)+'\n');print('compositions',len(results),'failures',len(fail));print(json.dumps(fail,indent=2))
