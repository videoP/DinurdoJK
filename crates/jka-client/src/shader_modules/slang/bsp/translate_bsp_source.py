"""Offline deterministic source port for the checked-in BSP shader dialect.
No Naga, no runtime shader translation, no compiler artifact generation.
Accepts the trusted, fully composed WGSL from the original Rust source route.
Fails on unfamiliar top-level syntax. Slang compilation/reflection still required.
"""
import re, json, argparse, hashlib
from pathlib import Path
from collections import defaultdict

TEX = {'texture_2d':'Texture2D<float4>', 'texture_2d_array':'Texture2DArray<float4>', 'texture_3d':'Texture3D<float4>', 'texture_cube':'TextureCube<float4>', 'texture_depth_2d_array':'Texture2DArray<float>', 'texture_depth_cube_array':'TextureCubeArray<float>', 'texture_depth_2d':'Texture2D<float>', 'texture_multisampled_2d':'Texture2DMS<float4>'}
RESERVED={'out':'djk_out','sample':'djk_sample','input':'input','linear':'djk_linear','point':'djk_point','matrix':'djk_matrix','vector':'djk_vector','register':'djk_register','texture':'djk_texture','pass':'djk_pass','namespace':'djk_namespace','groupshared':'djk_groupshared','inout':'djk_inout','uniform':'djk_uniform','row_major':'djk_row_major','column_major':'djk_column_major','half':'djk_half','precise':'djk_precise','smooth':'djk_smooth','flat':'djk_flat'}
# Attributes are parsed before identifier escaping. Struct field names use same map.
def ident(n):return RESERVED.get(n,n)
def clean(s):return re.sub(r'/\*.*?\*/|//[^\n]*','',s,flags=re.S)
def end_bal(s,start,a='(',b=')'):
 assert s[start]==a,(s[start:start+50],a);d=1
 for i in range(start+1,len(s)):
  if s[i]==a:d+=1
  elif s[i]==b:
   d-=1
   if d==0:return i
 raise ValueError('unbalanced '+s[start:start+60])
def split(s,angles=True):
 ret=[];start=0;d=0
 for i,c in enumerate(s):
  if c in ('([{'+'<'*angles):d+=1
  elif c in (')]}'+ '>'*angles):d-=1
  elif c==',' and d==0:ret.append(s[start:i].strip());start=i+1
 if s[start:].strip():ret.append(s[start:].strip())
 return ret

def typ(t):
 t=t.strip();t=re.sub(r'\s+','',t)
 if t in ('f32','u32','i32','bool'):return {'f32':'float','u32':'uint','i32':'int','bool':'bool'}[t]
 m=re.fullmatch(r'vec([234])<([a-z0-9]+)>',t)
 if m:return typ(m[2])+m[1]
 m=re.fullmatch(r'mat([234])x([234])<f32>',t)
 if m:return 'float'+m[1]+'x'+m[2] # WGSL columns stored as Slang rows.
 k=t.split('<')[0]
 if k in TEX:return TEX[k]
 if t=='sampler':return 'SamplerState'
 if t=='sampler_comparison':return 'SamplerComparisonState'
 if re.fullmatch(r'\w+',t):return ident(t)
 raise ValueError('unsupported type '+t)

def decl(n,t):
 if t.startswith('array<'):
  a=split(t[t.index('<')+1:-1]);assert len(a)==2,(n,t)
  return f'{typ(a[0])} {ident(n)}[{a[1].removesuffix("u")}]'
 return f'{typ(t)} {ident(n)}'

def attrs(a):
 loc=re.search(r'@location\((\d+)\)',a); builtin=re.search(r'@builtin\((\w+)\)',a)
 semantic=''; prefix=''
 if loc:prefix=f'[[vk::location({loc[1]})]] ';semantic=' : TEXCOORD'+loc[1]
 if builtin:semantic=' : '+{'position':'SV_Position','vertex_index':'SV_VertexID','instance_index':'SV_InstanceID','front_facing':'SV_IsFrontFace','frag_depth':'SV_Depth'}[builtin[1]]
 if '@invariant' in a:prefix+='[[vk::invariant]] precise '
 if re.search(r'@interpolate\(flat\)',a):prefix+='nointerpolation '
 elif 'centroid' in a:prefix+='centroid '
 return prefix,semantic

def field(a):
 m=re.fullmatch(r'((?:@\w+(?:\([^)]*\))?\s*)*)(\w+)\s*:\s*(.*)',a,re.S);assert m,a
 p,s=attrs(m[1]);return p+decl(m[2],m[3])+s

def parse(s):
 s=clean(s);i=0;items=[]
 while i<len(s):
  while i<len(s) and (s[i].isspace() or s[i]==';'):i+=1
  if i==len(s):break
  start=i; a=''
  while i<len(s) and s[i]=='@':
   m=re.match(r'@\w+',s[i:]);assert m;s0=i;i+=m.end()
   if i<len(s) and s[i]=='(':i=end_bal(s,i)+1
   a+=s[s0:i]+' '
   while i<len(s) and s[i].isspace():i+=1
  m=re.match(r'(struct|fn|const|override|var)\b',s[i:]);assert m,s[i:i+100]
  kind=m[1];i+=m.end()
  while s[i].isspace():i+=1
  mode=''
  if s[i]=='<':j=end_bal(s,i,'<','>');mode=s[i+1:j];i=j+1
  while s[i].isspace():i+=1
  m=re.match(r'\w+',s[i:]);assert m,s[i:i+100];name=m[0];i+=m.end()
  if kind in ('struct','fn'):
   b=s.index('{',i);end=end_bal(s,b,'{','}'); head=s[i:b];body=s[b+1:end];i=end+1
  else:
   end=s.index(';',i);head=s[i:end];body='';i=end+1
  items.append(dict(kind=kind,name=name,attributes=a,mode=mode,head=head,body=body,raw=s[start:i]))
 assert len({x['name'] for x in items})==len(items),[x for x in items if sum(y['name']==x['name'] for y in items)>1]
 return items

def rewrite_calls(s,name,cb):
 # Inside-out so nested calls to same function are rewritten as well.
 pat=re.compile(r'\b'+name+r'\s*\(')
 for _ in range(10000):
  matches=list(pat.finditer(s))
  if not matches:return s
  m=matches[-1]; b=m.end()-1;e=end_bal(s,b)
  val=cb(split(s[b+1:e],False));s=s[:m.start()]+val+s[e+1:]
 raise ValueError('rewrite did not terminate '+name)

def convert_types(s):
 s=re.sub(r'\b(vec[234]|mat[234]x[234])\s*<\s*(f32|u32|i32|bool)\s*>',lambda m:typ(m[1]+'<'+m[2]+'>'),s)
 for k,v in [('f32','float'),('u32','uint'),('i32','int')]:s=re.sub(r'\b'+k+r'\b',v,s)
 # Inferred vector constructors in this source have float operands except exact integer texture coordinates.
 s=re.sub(r'\bvec2\((0|1),\s*(0|1)\)',r'int2(\1, \2)',s)
 s=re.sub(r'\bvec2\(0\)',r'int2(0)',s)
 s=re.sub(r'\bvec([234])\s*\(',r'float\1(',s)
 return s

MATRIX_LHS=r'(?:\b(?:camera\.(?:view_proj|unjittered_view_proj|previous_unjittered_view_proj)|shadow_settings\.view_proj\[[^\]\n]+\]|lighting_settings\.original_sun_shadow_view_proj|irradiance_volume_info\.light_from_world|ocean_optics\.inverse_view_projection|p\.world_to_tangent|world_to_tangent|rotation|frame)(?![\w.\[]))'
# Captures RHS single primary (call, member, parenthesized expression). All matrix products in this dialect are matrix times vector.
def matrix_products(s):
 pat=re.compile(MATRIX_LHS+r'\s*\*\s*')
 pos=0
 while (m:=pat.search(s,pos)):
  lhs=m[0].rsplit('*',1)[0].strip();j=m.end();k=j
  if s[k]=='(':k=end_bal(s,k)+1
  else:
   x=re.match(r'\w+',s[k:]);assert x,s[k:k+80];k+=x.end()
   if k<len(s) and s[k]=='(':k=end_bal(s,k)+1
  while k<len(s):
   if s[k]=='.':x=re.match(r'\.\w+',s[k:]);assert x;k+=x.end()
   elif s[k]=='[':k=end_bal(s,k,'[',']')+1
   else:break
  rhs=s[j:k];repl=f'mul({rhs}, {lhs})';s=s[:m.start()]+repl+s[k:];pos=m.start()+len(repl)
 return s

def body_port(s):
 # WGSL block local zero initialization (including generated varying reconstruction).
 s=re.sub(r'\bvar\s+(\w+)\s*:\s*([\w<>]+)\s*;',lambda m:f'{typ(m[2])} {m[1]} = ({typ(m[2])})0;',s)
 s=re.sub(r'\b(?:let|var)\s+(\w+)\s*:\s*([\w<>]+)\s*=',lambda m:f'{typ(m[2])} {m[1]} =',s)
 # All local fixed array constructors in these templates are initialized from a literal list.
 pat=re.compile(r'\blet\s+(\w+)\s*=\s*array<')
 while (m:=pat.search(s)):
  b=m.end()-1;e=end_bal(s,b,'<','>');t,n=split(s[b+1:e]);j=e+1
  while s[j].isspace():j+=1
  k=end_bal(s,j);s=s[:m.start()]+f'{typ(t)} {m[1]}[{n}] = {{'+s[j+1:k]+'}'+s[k+1:]
 # WGSL positional struct constructors use explicit Slang helper factories (see emit).
 s=convert_types(s)
 s=re.sub(r'\b(\d+)i\b',r'\1',s)
 s=re.sub(r'\bbitcast<\s*(float[234]?|uint[234]?|int[234]?)\s*>\s*\(',lambda m:('asfloat' if m[1].startswith('float') else 'asuint' if m[1].startswith('uint') else 'asint')+'(',s)
 # Alias builtins (argument order of WGSL select is retained by djk_select).
 for k,v in {'select':'djk_select','mix':'lerp','fract':'frac','inverseSqrt':'rsqrt','dpdx':'ddx','dpdy':'ddy','dpdxFine':'ddx_fine','dpdyFine':'ddy_fine','dpdxCoarse':'ddx_coarse','dpdyCoarse':'ddy_coarse','atan2':'atan2','countOneBits':'countbits','firstLeadingBit':'firstbithigh','firstTrailingBit':'firstbitlow','reverseBits':'reversebits','extractBits':'djk_extractBits','insertBits':'djk_insertBits','pack2x16float':'djk_pack2x16float','unpack2x16float':'djk_unpack2x16float'}.items():
  s=re.sub(r'\b'+k+r'\s*\(',v+'(',s)
 s=re.sub(r'\barrayLength\(\s*&\s*(\w+)\s*\)',r'djk_length_\1()',s)
 s=re.sub(r'\bcoastal_surface\.failed\b','coastal_surface.Load(0)',s)
 # Replace runtime-tail struct with exact byte offsets (header 16 bytes, records 64 bytes).
 pat=re.compile(r'\bcoastal_surface\.cells\[')
 while (m:=pat.search(s)):
  b=m.end()-1;e=end_bal(s,b,'[',']');s=s[:m.start()]+'djk_coastal_record('+s[b+1:e]+')'+s[e+1:]
 s=matrix_products(s)
 # Slang requires a parenthesized condition; double parens are harmless.
 s=re.sub(r'\b(if|switch)\s*([^{}]+?)\s*\{',lambda m:m[1]+' ('+m[2].strip()+') {',s)
 s=re.sub(r'\bloop\s*\{','while (true) {',s)
 s=re.sub(r',\s*([)}])',r'\1',s)
 # Slang/HLSL reserved identifiers, including inferred locals and struct fields.
 s=re.sub(r'\b('+'|'.join(re.escape(k) for k in RESERVED if RESERVED[k]!=k)+r')\b',lambda m:ident(m[1]),s)
 return s

# Generic WGSL texture operations lowered to typed overloads. The only texture offsets used
# in the source are array layer / explicit mip; each overload preserves the operation kind.
def helper_library():
 out=['''// WGSL select evaluates both values. SPIR-V 1.3 requires vector conditions
// for vector results, so explicitly broadcast a scalar condition.
''']
 for t in ('float', 'int', 'uint', 'bool'):
  out.append(f'{t} djk_select({t} a, {t} b, bool c) {{ return select(c, b, a); }}')
  for n in (2, 3, 4):
   v = f'{t}{n}'
   out.append(f'{v} djk_select({v} a, {v} b, bool c) {{ return select(bool{n}(c), b, a); }}')
   out.append(f'{v} djk_select({v} a, {v} b, bool{n} c) {{ return select(c, b, a); }}')
 for kind,coord,n,layer,depth in [('Texture2D<float4>','float2',2,False,False),('Texture2DArray<float4>','float2',2,True,False),('Texture3D<float4>','float3',3,False,False),('TextureCube<float4>','float3',2,False,False),('Texture2DArray<float>','float2',2,True,True),('TextureCubeArray<float>','float3',2,True,True),('Texture2D<float>','float2',2,False,True)]:
  rt='float' if depth else 'float4';full=f'float{int(coord[-1])+1}(uv, float(layer))' if layer else 'uv';lp=', int layer' if layer else '';cmp='SamplerComparisonState' if depth else 'SamplerState'
  if not depth:
   out.append(f'{rt} textureSample({kind} tex, {cmp} samp, {coord} uv{lp}) {{ return tex.Sample(samp, {full}); }}')
   out.append(f'{rt} textureSampleLevel({kind} tex, {cmp} samp, {coord} uv{lp}, float lod) {{ return tex.SampleLevel(samp, {full}, lod); }}')
   out.append(f'{rt} textureSampleGrad({kind} tex, {cmp} samp, {coord} uv{lp}, {coord} dx, {coord} dy) {{ return tex.SampleGrad(samp, {full}, dx, dy); }}')
  else:
   out.append(f'float textureSampleCompare({kind} tex, {cmp} samp, {coord} uv{lp}, float refz) {{ return tex.SampleCmp(samp, {full}, refz); }}')
   out.append(f'float textureSampleCompareLevel({kind} tex, {cmp} samp, {coord} uv{lp}, float refz) {{ return tex.SampleCmpLevelZero(samp, {full}, refz); }}')
  dims='w,h,d' if n==3 else 'w,h';args=dims+(',layers' if layer else '')
  out.append(f'uint{n} textureDimensions({kind} tex, uint mip) {{ uint w,h,d,layers,levels; tex.GetDimensions(mip,{args},levels); return uint{n}({dims}); }}')
  out.append(f'uint{n} textureDimensions({kind} tex) {{ return textureDimensions(tex, 0u); }}')
  out.append(f'uint textureNumLevels({kind} tex) {{ uint w,h,d,layers,levels; tex.GetDimensions(0u,{args},levels); return levels; }}')
  if layer:out.append(f'uint textureNumLayers({kind} tex) {{ uint w,h,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return layers; }}')
  if 'Cube' not in kind:
   lc=f'int{n+2}(p,layer,mip)' if layer else f'int{n+1}(p,mip)'
   out.append(f'{rt} textureLoad({kind} tex, int{n} p{lp}, int mip) {{ return tex.Load({lc}); }}')
 return '\n'.join(out)+'\n'

def render(items,entries,label):
 by={x['name']:x for x in items};structs={x['name']:x for x in items if x['kind']=='struct'}
 # Exact symbol reference closure, conservatively includes collisions with local fields.
 required=set();todo=list(entries)
 while todo:
  name=todo.pop()
  if name in required:continue
  if name not in by:raise ValueError('missing entry '+name)
  required.add(name);x=by[name]
  for word in re.findall(r'\b\w+\b',x['head']+' '+x['body']):
   if word in by and word not in required and not (by[word]['kind']=='fn' and ('@vertex' in by[word]['attributes'] or '@fragment' in by[word]['attributes']) and word not in entries):todo.append(word)
 # CoastalSurface is a runtime-tail record; keep header+stride semantics through ByteAddressBuffer.
 required.discard('CoastalSurface')
 text=['// WP01 full source candidate; '+label+'\n// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.\n// Only requested BSP entry points emitted; shared helpers retain original code.\n#include "full_compat.slang"\n'];meta={'entries':list(entries),'structs':{},'bindings':{},'overrides':{},'functions':[]}
 # Render structs in original order (WGSL structs in supplied source declared before use).
 constructors=[]
 for x in items:
  name=x['name'];kind=x['kind']
  if name not in required or kind!='struct':continue
  fs=split(x['body']);text.append(f'struct {name} {{\n    '+';\n    '.join(field(f) for f in fs)+';\n};\n');meta['structs'][name]=fs
  # WGSL aggregate factories for actual constructor calls only. No array/resource fields in used constructors.
  callers=[y for y in items if y['name'] in required and y['kind']=='fn' and re.search(r'\b'+name+r'\s*\(',y['body'])]
  if callers:
   names=[];params=[]
   for f in fs:
    m=re.fullmatch(r'(\w+)\s*:\s*(.*)',f,re.S);assert m,(name,f);n,t=m.groups();params.append(decl('v_'+n,t));names.append(n)
   constructors.append((name,f'{name} djk_make_{name}('+', '.join(params)+f') {{ {name} r = ({name})0; '+ ' '.join(f'r.{ident(n)} = v_{n};' for n in names)+' return r; }\n'))
 for name,f in constructors:text.append(f)
 # Bindings / constants before functions; order of constants retained. Slang's global static constants fold at compile time.
 for x in items:
  name=x['name'];kind=x['kind'];head=x['head'].strip()
  if name not in required or kind not in ('var','const','override'):continue
  if kind in ('const','override'):
   m=re.fullmatch(r':\s*([^=]+?)\s*=\s*(.*)',head,re.S)
   if m:t,v=m.groups();v=body_port(v)
   else:
    m=re.fullmatch(r'=\s*(\w+)\s*\((.*)\)',head,re.S);assert m,(name,head);t,params=m.groups();assert t in structs;v='{'+body_port(params)+'}'
   if kind=='override':
    text.append(f'#ifndef DJK_{name}\n#define DJK_{name} {v}\n#endif\nstatic const {typ(t)} {name} = DJK_{name};\n');meta['overrides'][name]=v
   else:text.append(f'static const {typ(t)} {name} = {v};\n')
  else:
   t=head.lstrip(':').strip();g=re.search(r'@group\((\d+)\)',x['attributes']);b=re.search(r'@binding\((\d+)\)',x['attributes']);mode=x['mode'].replace(' ','')
   if mode=='private':text.append(f'static {typ(t)} {ident(name)} = ({typ(t)})0;\n');continue
   assert g and b,(name,x);g=int(g[1]);b=int(b[1]);r='t'
   if mode=='uniform':tt='ConstantBuffer<'+typ(t)+'>';r='b'
   elif mode=='storage,read':
    if name=='coastal_surface':tt='ByteAddressBuffer'
    else:assert t.startswith('array<'),(name,t);tt='StructuredBuffer<'+typ(t[6:-1])+'>'
   elif not mode:
    tt=typ(t);r='s' if tt.startswith('Sampler') else 't'
   else:raise ValueError((name,mode))
   # Stock-footstep and additive clamp share exact sampler binding by design.
   same=[n for n,v in meta['bindings'].items() if (v['group'],v['binding'])==(g,b)]
   if same:
    prev=same[0];assert meta['bindings'][prev]['slang_type']==tt,(name,prev,tt);text.append(f'#define {ident(name)} {ident(prev)}\n')
   else:text.append(f'[[vk::binding({b}, {g})]] {tt} {ident(name)} : register({r}{b}, space{g});\n')
   meta['bindings'][name]={'group':g,'binding':b,'wgsl_type':t,'slang_type':tt,'alias_of':same[0] if same else None}
   if tt.startswith('StructuredBuffer'):text.append(f'uint djk_length_{name}() {{ uint n, stride; {ident(name)}.GetDimensions(n,stride); return n; }}\n')
 if 'coastal_surface' in meta['bindings']:
  text.append('CoastalPresentation djk_coastal_record(uint k) { uint at = 16u + k*64u; CoastalPresentation r; r.previous=asfloat(coastal_surface.Load4(at)); r.current=asfloat(coastal_surface.Load4(at+16u)); r.slopes=asfloat(coastal_surface.Load4(at+32u)); r.accounting=asfloat(coastal_surface.Load4(at+48u)); return r; }\n')
 # Explicit material value copies at the original WGSL by-value call sites.
 # This avoids relying on implicit ConstantBuffer<T> conversion in Slang.
 for n in ('material','additive_stage1','additive_stage2'):
  if n not in meta['bindings']:continue
  lines=['Material m;']
  for f in split(structs['Material']['body']):
   nm,ty=f.split(':',1);nm=ident(nm.strip());ty=ty.strip()
   if ty.startswith('array<'):
    t,c=split(ty[6:-1]);lines.extend(f'm.{nm}[{i}] = {n}.{nm}[{i}];' for i in range(int(c)))
   else:lines.append(f'm.{nm} = {n}.{nm};')
  text.append(f'Material djk_value_{n}() {{ '+' '.join(lines)+' return m; }\n')
 # Functions may be called before definition in WGSL. Emit explicit prototypes for plain helpers,
 # preserving all texture/sampler parameter types. Slang overload resolution can then see them.
 functions=[]
 for x in items:
  name=x['name'];kind=x['kind']
  if name not in required or kind!='fn':continue
  h=x['head'].strip();assert h[0]=='(';j=end_bal(h,0);args=split(h[1:j]);tail=h[j+1:].strip();a=x['attributes'];stage='vertex' if '@vertex' in a else 'fragment' if '@fragment' in a else None
  r='void';sem=''
  if tail:
   assert tail.startswith('->'),(name,tail);tail=tail[2:].strip();m=re.match(r'((?:@\w+(?:\([^)]*\))?\s*)*)(.*)',tail,re.S);r=typ(m[2]);ret=m[1];loc=re.search(r'@location\((\d+)\)',ret)
   if loc:sem=' : SV_Target'+loc[1]
   elif ret:raise ValueError((name,ret))
  sig=r+' '+ident(name)+'('+', '.join(field(f) for f in args)+')'+sem
  body=x['body']
  for c,_ in constructors:body=re.sub(r'\b'+c+r'\s*\(',f'djk_make_{c}(',body)
  body=body_port(body)
  for n in ('material','additive_stage1','additive_stage2'):
   if n in meta['bindings']:
    body=re.sub(r'(?<=[(,])(\s*)'+n+r'(?=\s*[,)] )'.replace(' ', ''),lambda m:m[1]+'djk_value_'+n+'()',body)
  if re.search(r'\b(?:array<|bitcast<|vec[234]<|mat\dx\d<|@\w+|continuing\s*\{|break if|ptr<)',body):raise ValueError((name,'unhandled syntax',body[:200]))
  functions.append((name,stage,sig,body));meta['functions'].append(name)
 for n,st,sig,b in functions:
  if not st:text.append(sig+';\n')
 for n,st,sig,b in functions:
  text.append(('\n[shader("'+st+'")]\n' if st else '\n')+sig+' {\n'+b.strip()+'\n}\n')
 return '\n'.join(text),meta

def translate(src,entries,label):return render(parse(src),entries,label)

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('source',type=Path);p.add_argument('output',type=Path);p.add_argument('--entry',action='append',required=True);a=p.parse_args()
 s=a.source.read_text();out,m=translate(s,a.entry,a.source.name);a.output.write_text(out);a.output.with_suffix('.interface.json').write_text(json.dumps(m,indent=2)+'\n');(a.output.parent/'full_compat.slang').write_text(helper_library())
