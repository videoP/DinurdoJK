#!/usr/bin/env python3
"""Source-level WGSL -> Slang migration utility for the WP04 snapshot.
This is offline only; never executes at shader load. No compiler validation implied.
"""
import re, hashlib, json, pathlib, sys, zipfile
from collections import Counter
from pathlib import Path
import os
ROOT=Path(os.environ['WP04_REPO']); OUT=Path(os.environ.get('WP04_OUT',str(Path(__file__).resolve().parent.parent)))
Z=zipfile.ZipFile(os.environ['WP04_NINJA_ZIP'])

def read(p):
 return (Z.read(p.split('/',1)[1]).decode() if p.startswith('DinurdoJK-ninja/') else (ROOT/p).read_text()).replace('\r\n','\n')

def strip(s):return re.sub(r'/\*.*?\*/|//[^\n]*',lambda m:'\n'*m[0].count('\n'),s,flags=re.S)
def close(s,i,op='(',cl=')'):
 d=1;j=i+1
 while d and j<len(s):
  d+=(s[j]==op)-(s[j]==cl);j+=1
 if d:raise ValueError('unbalanced '+s[max(0,i-30):i+100])
 return j

def split(s,types=False):
 p=[];start=0;stack=[]
 for i,c in enumerate(s):
  if c in '([{':stack.append({'(':')','[':']','{':'}'}[c])
  elif types and c=='<':stack.append('>')
  elif stack and c==stack[-1]:stack.pop()
  elif c==',' and not stack:p.append(s[start:i].strip());start=i+1
 p.append(s[start:].strip());return [x for x in p if x]

def rewrite_calls(s,callback):
 # Scan recursively, including generic constructors. Skip angle brackets in comparisons.
 rx=re.compile(r'\b(\w+)(?:\s*<(?=[\w\s,<>]+>))?\s*\(')
 # actual generic constructs processed separately; nested calls from right to left.
 matches=list(re.finditer(r'\b(\w+)\s*\(',s));
 for m in reversed(matches):
  i=m.end()-1
  try:j=close(s,i)
  except ValueError:continue
  args=split(s[i+1:j-1]);replacement=callback(m[1],args)
  if replacement is not None:s=s[:m.start()]+replacement+s[j:]
 return s

scalar={'f32':'float','i32':'int','u32':'uint','f16':'half','bool':'bool'}
fmt={'rgba16float':('rgba16f','float4'),'rgba32float':('rgba32f','float4'),'r32float':('r32f','float'),'rg32float':('rg32f','float2'),'rgba8unorm':('rgba8','float4'),'__NINJA_STORAGE__':('WP_NINJA_IMAGE_FORMAT','float4'),'FIELD_FORMAT':('WP_FIELD_IMAGE_FORMAT','float4')}
tex={'2d':'Texture2D','2d_array':'Texture2DArray','3d':'Texture3D','cube':'TextureCube','cube_array':'TextureCubeArray','multisampled_2d':'Texture2DMS'}
def ty(s):
 s=s.strip();m=re.fullmatch(r'(\w+)\s*(?:<(.*)>)?',s,re.S)
 if not m:return s
 n,a=m.groups();args=split(a,True) if a is not None else []
 if n in scalar:return scalar[n]
 if re.fullmatch('vec[234]',n):return scalar.get(args[0],args[0])+n[-1] if args else 'float'+n[-1]
 if re.fullmatch('mat[234]x[234]',n):return f'{scalar[args[0]]}{n[3]}x{n[5]}' # transpose logical columns into Slang rows
 if n=='array':return ty(args[0])+'['+(args[1] if len(args)>1 else '')+']'
 if n=='atomic':return 'Atomic<'+ty(args[0])+'>'
 if n=='ptr':return 'inout '+ty(args[1])
 if n=='sampler':return 'SamplerState'
 if n=='sampler_comparison':return 'SamplerComparisonState'
 if n.startswith('texture_depth_'):return tex[n[14:]]+'<float>'
 if n.startswith('texture_storage_'):return 'RW'+tex[n[16:]]+'<'+fmt[args[0]][1]+'>'
 if n.startswith('texture_'):return tex[n[8:]]+'<'+ty(args[0])+'4>'
 return s

def decl(t,n):
 m=re.match(r'^(.*?)(\[.*\])$',t)
 return f'{m[1]} {n}{m[2]}' if m else f'{t} {n}'
semantics={'position':'SV_Position','vertex_index':'SV_VertexID','instance_index':'SV_InstanceID','front_facing':'SV_IsFrontFace','frag_depth':'SV_Depth','global_invocation_id':'SV_DispatchThreadID','local_invocation_id':'SV_GroupThreadID','local_invocation_index':'SV_GroupIndex','workgroup_id':'SV_GroupID','sample_index':'SV_SampleIndex','sample_mask':'SV_Coverage','num_workgroups':'WP_UNMAPPED_NumWorkgroups'}
def attrs(s,output=False):
 at=dict((m[1],m[2] or '') for m in re.finditer(r'@(\w+)(?:\(([^)]*)\))?',s))
 pre='';sem=''
 if 'builtin' in at:sem=' : '+semantics.get(at['builtin'],'WP_UNMAPPED_'+at['builtin'])
 if 'location' in at:
  sem=' : '+('SV_Target' if output else 'TEXCOORD')+at['location'];pre=f'[[vk::location({at["location"]})]] '
 if 'interpolate' in at:
  v=at['interpolate'];pre+=('nointerpolation ' if 'flat' in v else 'noperspective ' if 'linear' in v else '')+('centroid ' if 'centroid' in v else 'sample ' if 'sample' in v else '')
 if 'invariant' in at:pre+='precise '
 return pre,sem

def parsefield(f,out=False):
 m=re.fullmatch(r'((?:@\w+(?:\([^)]*\))?\s*)*)(\w+)\s*:\s*(.+)',f,re.S)
 if not m:raise ValueError('field '+f)
 pre,sem=attrs(m[1],out);return pre+decl(ty(m[3]),m[2])+sem, m[2],m[3],m[1]

def convert(s,origin):
 s=strip(s); issues=[]; bindings=[]; interfaces=[]; overrides={}; aliases={}; arrays={}; ptrs=set(); single=set(); matrix_names=set(); structs={}
 # Import/defines are handled by composition, not discarded without recording.
 imports=re.findall(r'(?m)^\s*#import\s+([^\n]+)',s)
 s=re.sub(r'(?m)^\s*#(?:import|define_import_path)\s+[^\n]+','',s)
 s=re.sub(r'(?m)^\s*#(ifdef|ifndef|else|endif)\b([^\n]*)',lambda m:'\n#'+m[1]+m[2]+'\n',s)
 s=re.sub(r'(?<!\w)#([A-Z][A-Z0-9_]+)',r'WP_DEF_\1',s)
 s=re.sub(r'@diagnostic\([^)]*\)|\bdiagnostic\([^;]+\);','',s)
 # Determine fragment output structs from actual function signatures (not generic varying structs).
 outputs=set(re.findall(r'@fragment\s+fn\s+\w+\s*\([^{}]*?\)\s*->\s*(\w+)\s*\{',s))
 def st(m):
  fields=[];raw=[];n=m[1]
  for x in split(m[2],True):
   f,k,t,a=parsefield(x,n in outputs);fields.append('    '+f+';');raw.append({'name':k,'wgsl_type':t,'attributes':a.strip()})
   if re.match(r'(?:array<\s*)?mat\d+x\d+',t):matrix_names.add(k)
  structs[n]=raw
  return 'struct '+n+' {\n'+'\n'.join(fields)+'\n};'
 s=re.sub(r'\bstruct\s+(\w+)\s*\{([^}]+)\}\s*;?',st,s)
 def res(m):
  g,b,mode,n,t=m.groups();mode=(mode or '').replace(' ','');t=t.strip();attr='';cls=''
  if mode=='uniform':typ='ConstantBuffer<'+ty(t)+'>';cls='b'
  elif mode.startswith('storage'):
   a=re.fullmatch(r'array\s*<\s*(.*)>',t,re.S);el=split(a[1],True)[0] if a else t
   rw=mode.endswith('read_write');typ=('RW' if rw else '')+'StructuredBuffer<'+ty(el)+'>';cls='u' if rw else 't'
   if not a:single.add(n)
  else:
   typ=ty(t);cls='s' if 'Sampler' in typ else 'u' if typ.startswith('RW') else 't'
   if t.startswith('texture_storage_'):
    f=fmt[split(t[t.index('<')+1:-1],True)[0]][0];attr='[vk::image_format('+ (f if f.startswith('WP_') else '"'+f+'"') +')] '
  bindings.append({'group':int(g),'binding':int(b),'name':n,'wgsl_type':t,'address_space':mode,'candidate_type':typ,'dxil_fixture_register':f'{cls}{b}, space{g}'})
  return f'[[vk::binding({b}, {g})]] {attr}{typ} {n} : register({cls}{b}, space{g});'
 s=re.sub(r'@group\s*\((\d+)\)\s*@binding\s*\((\d+)\)\s*var(?:<([^>]+)>)?\s+(\w+)\s*:\s*([^;]+);',res,s)
 for n in single:s=re.sub(r'(?<!\.)\b'+n+r'\b(?!\s*:)',n+'[0]',s)
 # Function signatures before expression rewrite.
 rx=re.compile(r'(?:(@(?:compute|vertex|fragment))\s*)?(?:@workgroup_size\s*\(([^)]*)\)\s*)?\bfn\s+(\w+)\s*\(')
 pos=0
 while (m:=rx.search(s,pos)):
  j=close(s,m.end()-1);raw=s[m.end():j-1];k=s.index('{',j);tail=s[j:k].strip();ret='void';rpre=rsem='';stage=(m[1] or '').lstrip('@');name=m[3];pars=[];meta=[]
  for p in split(raw,True):
   f,n,t,a=parsefield(p);pars.append(f);meta.append({'name':n,'wgsl_type':t,'attributes':a.strip()})
   if t.startswith('ptr<'):ptrs.add(n)
   if re.match(r'mat\d+x\d+',t):matrix_names.add(n)
  if tail:
   mm=re.fullmatch(r'->\s*((?:@\w+(?:\([^)]*\))?\s*)*)(.+)',tail,re.S)
   if not mm:raise ValueError('return '+tail)
   rpre,rsem=attrs(mm[1],stage=='fragment');ret=ty(mm[2])
   # A scalar/vector fragment return gets its location from SV_TargetN.
   # Slang's vk::location attribute cannot annotate the function itself.
   if stage=='fragment' and rsem.startswith(' : SV_Target'):rpre=''
  stagepre='[shader("'+stage+'")]\n' if stage else ''
  if m[2]:stagepre+='[numthreads('+', '.join((split(m[2])+['1','1'])[:3])+')]\n'
  if stage:interfaces.append({'entry':name,'stage':stage,'parameters':meta,'return':tail,'workgroup':m[2]})
  ss=stagepre+rpre+ret+' '+name+'('+', '.join(pars)+')'+rsem+' '
  s=s[:m.start()]+ss+s[k:];pos=m.start()+len(ss)
 # Globals and constants. Override uses a compile-time define, not a uniform or dynamic branch.
 def ov(m):
  n,t,d=m.groups();t=ty(t);d=(d or '').strip();overrides[n]={'type':t,'default':d or None}
  pre=f'#ifndef WP_OVERRIDE_{n}\n'+(f'#define WP_OVERRIDE_{n} ({d})\n' if d else f'#error Missing pipeline specialization {n}\n')+'#endif\n'
  return pre+f'static const {decl(t,n)} = WP_OVERRIDE_{n};'
 s=re.sub(r'\boverride\s+(\w+)\s*:\s*([^=;]+?)(?:\s*=\s*([^;]+))?;',ov,s)
 def glob(m):
  mode,n,t,init=m.groups();tt=ty(t);return ('groupshared ' if mode=='workgroup' else 'static ')+decl(tt,n)+((' = '+init.strip()) if init else (' = ('+tt+')0' if mode=='private' else ''))+';'
 s=re.sub(r'\bvar<(workgroup|private)>\s*(\w+)\s*:\s*([^;=]+)(?:=([^;]+))?;',glob,s)
 def con(m):
  n,t=m.groups();return 'static const '+decl(ty(t),n)+' ='
 s=re.sub(r'\bconst\s+(\w+)\s*:\s*([^;=]+)\s*=',con,s)
 # Untyped const declarations are translated to immutable Slang locals or static globals. Existing WGSL declarations all typed except a few locals.
 s=re.sub(r'\bconst\s+(\w+)\s*=',r'static const let \1 =',s)
 s=re.sub(r'\balias\s+(\w+)\s*=\s*([^;]+);',lambda m:f'typealias {m[1]} = {ty(m[2])};',s)
 # Typed local vars: WGSL zero-initializes locals, Slang does not.
 def loc(m):
  mode,n,t,end=m.groups();t=ty(t);return f'{mode} {n}: {t}'+(' = ('+t+')0;' if end==';' else ' =')
 s=re.sub(r'\b(var|let)\s+(\w+)\s*:\s*([^=;\n]+?)\s*([=;])',loc,s)
 # Array constructor: typed temporary via an explicit typed initializer helper; constant array initializers become brace lists.
 arpat=re.compile(r'\barray\s*<')
 pos=0
 while (m:=arpat.search(s,pos)):
  i=m.end()-1;j=close(s,i,'<','>');args=split(s[i+1:j-1],True);tt=ty(args[0]);k=j
  while k<len(s) and s[k].isspace():k+=1
  if k<len(s) and s[k]=='(':
   e=close(s,k);vals=split(s[k+1:e-1]);num=args[1] if len(args)>1 else str(len(vals));key=(tt,num,len(vals));name='wp_array_'+hashlib.sha1(repr(key).encode()).hexdigest()[:10];arrays[key]=name
   # Array constructor values may contain nested arrays; processed in following iterations.
   replacement=name+'('+s[k+1:e-1]+')';s=s[:m.start()]+replacement+s[e:];pos=m.start()+len(name)+1
  else:
   replacement=ty(s[m.start():j]);s=s[:m.start()]+replacement+s[j:];pos=m.start()+len(replacement)
 # WGSL vector/matrix constructor syntax and scalar aliases.
 s=re.sub(r'\b(vec[234]|mat[234]x[234])\s*<\s*(f32|u32|i32|f16|bool)\s*>',lambda m:ty(m[0]),s)
 s=re.sub(r'\batomic\s*<\s*(u32|i32)\s*>',lambda m:ty(m[0]),s)
 s=re.sub(r'\bbitcast\s*<\s*(float[234]?|uint[234]?|int[234]?|f32|u32|i32)\s*>',lambda m: 'asfloat' if m[1].startswith(('float','f32')) else 'asuint' if m[1].startswith(('uint','u32')) else 'asint',s)
 s=re.sub(r'\b(f32|i32|u32|f16)\b',lambda m:scalar[m[1]],s)
 # Remove reference deref/address-of only for known function pointers, atomic ops handled below.
 for n in ptrs:
  s=re.sub(r'\*\s*\b'+n+r'\b',n,s)
 # WGSL uses the transpose representation: mat(C,R) constructed from C column vectors becomes matrix(C,R) with C rows.
 # Replace matrix-vector products with mul(vector, transposed_matrix). Track known fields, including arrays and local assignments.
 matrix_names.update(re.findall(r'\b(?:let|var)\s+(\w+)\s*(?::\s*float[234]x[234])?\s*=\s*float[234]x[234]\s*\(',s))
 # Match matrix lvalue or member chain, RHS constructor/call/simple vector. Handle common exact source forms.
 # Work on nested groups from right to left to keep spans valid.
 mat_names=matrix_names|{'view_projection','inverse_view_projection','view_proj','inverse_projection','camera_world','projection','view','world_to_tangent','light_from_world','original_sun_shadow_view_proj','unit_to_world','view_from_world','world_from_view','projection_from_view','view_from_projection','world_from_clip','clip_from_world'}
 # Avoid ambiguous `view` (normal vector in water material) unless member or declared matrix.
 mat_names.discard('view')
 for m in reversed(list(re.finditer(r'(?P<lhs>\b(?:\w+\.)*(?:'+'|'.join(map(re.escape,sorted(mat_names,key=len,reverse=True)))+r')\b(?:\s*\[[^\]\n]+\])?)\s*\*\s*(?P<rhs>\w+(?:\.\w+)*)',s))):
  if m['lhs'].split('.')[-1] not in matrix_names and '.' not in m['lhs'] and m['lhs'] not in matrix_names:continue
  end=m.end();q=end
  while q<len(s) and s[q].isspace():q+=1
  if q<len(s) and s[q]=='(':end=close(s,q)
  lhs=m['lhs'];rhs=s[m.start('rhs'):end];s=s[:m.start()]+'mul('+rhs+', '+lhs+')'+s[end:]
 # Rewrite builtin calls with resource overloads. Slang select order condition,true,false.
 rename={'fract':'frac','mix':'lerp','inverseSqrt':'rsqrt','dpdx':'ddx','dpdy':'ddy','dpdxFine':'ddx_fine','dpdyFine':'ddy_fine','firstLeadingBit':'firstbithigh','workgroupBarrier':'GroupMemoryBarrierWithGroupSync','storageBarrier':'DeviceMemoryBarrierWithGroupSync','textureLoad':'wp_load','textureStore':'wp_store','textureSample':'wp_sample','textureSampleLevel':'wp_sample_level','textureSampleGrad':'wp_sample_grad','textureSampleBias':'wp_sample_bias','textureDimensions':'wp_dims','textureNumLayers':'wp_layers','textureNumSamples':'wp_samples','textureNumLevels':'wp_levels','textureSampleCompare':'wp_compare','textureSampleCompareLevel':'wp_compare_level','textureGather':'wp_gather','arrayLength':'wp_length','pack2x16float':'wp_pack_half','unpack2x16float':'wp_unpack_half','pack2x16snorm':'wp_pack_snorm','unpack2x16snorm':'wp_unpack_snorm'}
 def call(n,a):
  if n=='select' and len(a)==3:
   # Broadcast conditions when both branches explicitly construct the same vector type.
   vector = re.match(r'((?:float|half|int|uint|bool)([2-4]))\s*\(', a[0])
   condition = a[2]
   if vector and re.match(re.escape(vector[1]) + r'\s*\(', a[1]):
    condition = f'bool{vector[2]}({condition})'
   return f'select({condition}, {a[1]}, {a[0]})'
  if n.startswith('atomic') and a:return '('+a[0].lstrip('&').strip()+').'+n[6:].lower()+'('+', '.join(a[1:])+')'
  if n=='arrayLength' and a:return 'wp_length('+a[0].lstrip('&').strip()+')'
  if n in rename:return rename[n]+'('+', '.join(a)+')'
  if any(x.startswith('&') for x in a):return n+'('+', '.join(x[1:].strip() if x.startswith('&') else x for x in a)+')'
  return None
 s=rewrite_calls(s,call)
 # WGSL permits bare conditions; Slang requires parentheses, including if (expr) && expr.
 for m in reversed(list(re.finditer(r'\b(if|while|switch)\s*',s))):
  i=m.end();j=i;stack=[]
  while j<len(s):
   c=s[j]
   if c in '([':stack.append({'(':')','[':']'}[c])
   elif stack and c==stack[-1]:stack.pop()
   elif not stack and c in '{;':break
   j+=1
  if j>=len(s) or s[j]!='{':continue
  cond=s[i:j].strip()
  if cond.startswith('(') and close(cond,0)==len(cond):continue
  if cond:s=s[:i]+'('+cond+') '+s[j:]
 s=re.sub(r'\bloop\s*\{','while (true) {',s)
 # WGSL integer suffix `i` is signed int, float suffix h -> half.
 s=re.sub(r'(?<=\d)i\b','',s);s=re.sub(r'(?<=\d)h\b','h',s)
 # Standard Slang/HLSL keywords used as WGSL locals; rename consistently, preserve semantic tokens.
 for n in ('half','sample','point','line','triangle','out','in','input','output','pass','register','matrix','vector','groupshared','namespace','interface','discard','shared','texture','sampler'):
  if n in ('half','register','groupshared','discard'):continue
  # `sample` interpolation modifier must stay; declarations and uses of source identifiers renamed before attributes where practical.
  if n=='sample':s=re.sub(r'\bsample\b(?!\s+(?:float|int|uint|bool))','wp_sample_value',s)
  elif n not in ('matrix','vector','texture','sampler'):s=re.sub(r'\b'+n+r'\b','wp_'+n,s)
 # Local initializer helpers. Struct memberwise constructors are Slang's synthesized initializers; leave intact.
 helper=[]
 for (t,num,count),name in arrays.items():
  # array return uses modern syntax, and parameter types retain exact shape.
  if count==0:helper.append(f'func {name}() -> {t}[{num}] {{ return ({t}[{num}])0; }}')
  else:helper.append(f'func {name}('+', '.join(f'a{i}: {t}' for i in range(count))+f') -> {t}[{num}] {{ var a: {t}[{num}] = {{'+', '.join(f'a{i}' for i in range(count))+'}; return a; }')
 # Array helper definitions follow declarations in Slang (no forward declaration necessary).
 s=s+'\n'+'\n'.join(helper)+'\n'
 # Detect obvious residual constructs rather than assert compiler success.
 if re.search(r'@\w+|\bfn\s+\w+\s*\(|\bvar<|\btexture_\w+|\barray<|\bptr<',s):issues.append('residual WGSL constructs require review')
 if 'WP_UNMAPPED_' in s:issues.append('unmapped system semantic')
 if re.search(r'\bWP_DEF_',s):issues.append('requires exact composer shader definitions')
 if re.search(r'\bWP_(?:NINJA|FIELD)_IMAGE_FORMAT',s):issues.append('requires actual storage-format specialization')
 if imports:issues.append('imports must be expanded with actual composer module set')
 return s,{'bindings':bindings,'structs':structs,'interfaces':interfaces,'overrides':overrides,'imports':imports,'issues':issues,'source_sha256':hashlib.sha256(origin.encode()).hexdigest()}

def support():
 out=['// WP04 Slang texture and packing adapters; WGSL channel and array-coordinate conventions.','''#ifndef WP04_COMPAT_SLANG
#define WP04_COMPAT_SLANG
uint wp_pack_half(float2 v) { return f32tof16(v.x) | (f32tof16(v.y) << 16); }
float2 wp_unpack_half(uint v) { return float2(f16tof32(v & 65535u), f16tof32(v >> 16)); }
uint wp_pack_snorm(float2 v) { int2 i = int2(round(clamp(v, -1.0, 1.0) * 32767.0)); return (uint(i.x) & 65535u) | (uint(i.y) << 16); }
float2 wp_unpack_snorm(uint v) { return clamp(float2(int(v << 16) >> 16, int(v) >> 16) / 32767.0, -1.0, 1.0); }
uint wp_length<T>(StructuredBuffer<T> b) { uint n,s; b.GetDimensions(n,s); return n; }
uint wp_length<T>(RWStructuredBuffer<T> b) { uint n,s; b.GetDimensions(n,s); return n; }
''']
 for shape in ('2D','2DArray','3D','Cube','CubeArray'):
  for val in ('float4','float','uint4','int4'):
   if val in ('uint4','int4') and shape not in ('2D','2DArray','3D'):continue
   typ=f'Texture{shape}<{val}>'; arr=shape.endswith('Array'); dim=3 if shape=='3D' else 2; sampledim=3 if shape.startswith('Cube') or shape=='3D' else 2
   nd=dim+int(arr);ds=['w','h']+(['d'] if dim==3 else [])+(['l'] if arr else []);get=', '.join(ds);decls=', '.join(ds+['m']);dims=f'uint{dim}';coord=f'float{sampledim}';icoord=f'int{dim}';co='p';extra='';ic='p'
   if arr: extra=', int layer';co=f'float{sampledim+1}(p, float(layer))';ic=f'int{dim+1}(p, layer)'
   out.append(f'{dims} wp_dims({typ} t, uint mip = 0u) {{ uint {decls}; t.GetDimensions(mip, {get}, m); return {dims}({", ".join(ds[:dim])}); }}')
   out.append(f'uint wp_levels({typ} t) {{ uint {decls}; t.GetDimensions(0u, {get}, m); return m; }}')
   if arr:out.append(f'uint wp_layers({typ} t) {{ uint {decls}; t.GetDimensions(0u, {get}, m); return l; }}')
   if not shape.startswith('Cube'):out.append(f'{val} wp_load({typ} t, {icoord} p{extra}, int mip) {{ return t.Load(int{nd+1}({ic}, mip)); }}')
   if val not in ('float4','float'):continue
   out.append(f'{val} wp_sample({typ} t, SamplerState s, {coord} p{extra}) {{ return t.Sample(s, {co}); }}')
   out.append(f'{val} wp_sample_level({typ} t, SamplerState s, {coord} p{extra}, float mip) {{ return t.SampleLevel(s, {co}, mip); }}')
   out.append(f'{val} wp_sample_bias({typ} t, SamplerState s, {coord} p{extra}, float bias) {{ return t.SampleBias(s, {co}, bias); }}')
   out.append(f'{val} wp_sample_grad({typ} t, SamplerState s, {coord} p{extra}, {coord} dx, {coord} dy) {{ return t.SampleGrad(s, {co}, dx, dy); }}')
   if val=='float' and shape!='3D':
    out.append(f'float wp_compare({typ} t, SamplerComparisonState s, {coord} p{extra}, float refval) {{ return t.SampleCmp(s, {co}, refval); }}')
    out.append(f'float wp_compare_level({typ} t, SamplerComparisonState s, {coord} p{extra}, float refval) {{ return t.SampleCmpLevelZero(s, {co}, refval); }}')
   if shape in ('2D','2DArray'):
    if val=='float':out.append(f'float4 wp_gather({typ} t, SamplerState s, {coord} p{extra}) {{ return t.GatherRed(s, {co}); }}')
    else:
     out.append(f'float4 wp_gather(int channel, {typ} t, SamplerState s, {coord} p{extra}) {{ if(channel==0) return t.GatherRed(s, {co}); if(channel==1) return t.GatherGreen(s, {co}); if(channel==2) return t.GatherBlue(s, {co}); return t.GatherAlpha(s, {co}); }}')
 for shape in ('2D','2DArray','3D'):
  for val,component in [('float','x'),('float2','xy'),('float4','xyzw'),('uint4','xyzw'),('int4','xyzw')]:
   typ=f'RWTexture{shape}<{val}>';dim=3 if shape=='3D' else 2;arr=shape.endswith('Array');d=dim+int(arr);ds=['w','h']+(['d'] if dim==3 else [])+(['l'] if arr else []);get=', '.join(ds);coords=f'int{dim} p'+(', int layer' if arr else '');p=f'int{d}(p, layer)' if arr else 'p';v='uint4' if val=='uint4' else 'int4' if val=='int4' else 'float4';out.append(f'uint{dim} wp_dims({typ} t) {{ uint {get}; t.GetDimensions({get}); return uint{dim}({", ".join(ds[:dim])}); }}')
   if arr:out.append(f'uint wp_layers({typ} t) {{ uint {get}; t.GetDimensions({get}); return l; }}')
   out.append(f'void wp_store({typ} t, {coords}, {v} v) {{ t[{p}] = v.{component}; }}')
 for val in ('float','float4'):
  typ=f'Texture2DMS<{val}>'
  out.append(f'{val} wp_load({typ} t, int2 p, int sampleIndex) {{ return t.Load(p, sampleIndex); }}')
  out.append(f'uint2 wp_dims({typ} t) {{ uint w,h,n; t.GetDimensions(w,h,n); return uint2(w,h); }}')
  out.append(f'uint wp_samples({typ} t) {{ uint w,h,n; t.GetDimensions(w,h,n); return n; }}')
 out.append('#endif\n');return '\n'.join(out)

def main():
 j=json.loads((OUT/'port.json').read_text()); paths={e['original_source'].split('#')[0] for e in j['entries']}|{e['source'] for e in j['helper_sources']}; paths={p for p in paths if p.endswith('.wgsl')};
 # Include imported upstream shader modules consumed by the water paths; no general sky entry ownership.
 for d in ('vendor/blue-water-sea-and-sky/shared/render/shaders','vendor/blue-water-sea-and-sky/clouds/shaders','vendor/blue-water-sea-and-sky/sky/shaders'):
  if (ROOT/d).exists():
   for p in (ROOT/d).glob('*.wgsl'):
    if '#define_import_path' in p.read_text():paths.add(str(p.relative_to(ROOT)))
 # BSP's build-time regions have actual expanded reference paths.
 bsp=read('crates/jka-client-core/src/bsp.wgsl');
 for path in re.findall(r'// @djk-include ([^#\n]+)#',bsp):paths.add('crates/jka-client-core/src/shader_modules/'+path)
 dest=OUT/'translated';dest.mkdir(exist_ok=True);(dest/'wp04_compat.slang').write_text(support());catalog={};errors={}
 for p in sorted(paths):
  src=read(p); name=p.replace('/','__').replace('.wgsl','.slang');
  try:
   body,meta=convert(src,src);meta['slang_source']='translated/'+name;meta['origin']=p;meta['import_path']=next(iter(re.findall(r'(?m)^#define_import_path\s+(\S+)',src)),None);meta['source_sha256']=hashlib.sha256(src.encode()).hexdigest();catalog[p]=meta
   (dest/name).write_text('// WP04 translated source fragment: '+p+'\n// Source candidate: see source_catalog.json; composition and ABI verification required.\n'+body)
  except Exception as ex:errors[p]=str(ex)
 (OUT/'source_catalog.json').write_text(json.dumps(catalog,indent=2)+'\n');print('converted',len(catalog),'errors',len(errors));print(json.dumps(errors,indent=2));(OUT/'translation_errors.json').write_text(json.dumps(errors,indent=2)+'\n')
if __name__=='__main__':main()
