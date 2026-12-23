# Offline native-surface specialization generator. Uses checked-in host literal edits,
# preserving the host's order and rejected anchor combinations; never runs on game load.
import re, math
BITS={k:1<<int(v) for k,v in re.findall(r'pub const (\w+): u32 = 1 << (\d+);',C)}
BITS['SURFACE_ADAPTIVE_HYBRID']=BITS['SURFACE_WAVE_STATISTICS_DEBUG'];BITS['COST_PROBE_ALL']=(1<<13)-1
BITS['FAR_SHADER_DEFAULT']=sum(BITS[x] for x in ('COST_PROBE_SSR','COST_PROBE_REFRACTION','COST_PROBE_WAKE','COST_PROBE_SHELTER','FAR_SHADER_FOAM'))
# Parse strings and balanced parentheses without interpreting Rust code.
TOK=re.compile(LIT+r'|//[^\n]*|/\*[\s\S]*?\*/')
def delim(s,i,op='(',end=')'):
 depth=1;j=i+1
 while j<len(s):
  m=TOK.match(s,j)
  if m:j=m.end();continue
  if s[j]==op:depth+=1
  elif s[j]==end:
   depth-=1
   if depth==0:return j+1
  j+=1
 raise ValueError('Rust unbalanced delimiter')
def splitrust(s):
 a=[];i=j=0;stack=[]
 while j<len(s):
  m=TOK.match(s,j)
  if m:j=m.end();continue
  if s[j] in '([{':stack.append({'(':')','[':']','{':'}'}[s[j]])
  elif stack and s[j]==stack[-1]:stack.pop()
  elif s[j]==',' and not stack:a.append(s[i:j].strip());i=j+1
  j+=1
 a.append(s[i:].strip());return [x for x in a if x]
def rustval(s,ctx):
 s=s.strip().removeprefix('&')
 if re.fullmatch(LIT,s):return lit(s)
 if s in ctx:return ctx[s]
 if s.startswith('concat!('):return ''.join(rustval(x,ctx) for x in splitrust(s[len('concat!('):-1]))
 if s.startswith('format!('):
  parts=splitrust(s[len('format!('):-1]);fmt=rustval(parts[0],ctx);vals=[rustval(x,ctx) for x in parts[1:]];return fmt.format(*vals,**ctx)
 if s in ('WAVE_STATS_SPREAD','WAVE_STATS_SPREAD_GROUPS'):return const_str(s)
 raise ValueError('unsupported host literal expression '+s[:120])
def edits(src,code,ctx=None):
 ctx=ctx or {};pos=0
 # All host changes in these functions are literal replace_once/replace_span, except explicitly handled .replace and generated blocks.
 rx=re.compile(r'\b(replace_once|replace_span)\s*\(')
 while m:=rx.search(code,pos):
  j=delim(code,m.end()-1);args=splitrust(code[m.end():j-1]);pos=j
  a=[rustval(x,ctx) for x in args[1:]]
  src=replace(src,*a) if m[1]=='replace_once' else span(src,*a)
 return src
def fnbody(name):
 i=C.index('fn '+name+'(');j=C.index('{',i);return C[j+1:delim(C,j,'{','}')-1]
def probe_source(src,mask):
 code=fnbody('jka_cost_probe_source');pos=0
 on=lambda key:bool(mask & sum(BITS[x.strip()] for x in key.split('|')))
 while m:=re.search(r'if on\(([^)]+)\)([^\{]*)\{',code[pos:]):
  i=pos+m.end()-1;j=delim(code,i,'{','}');body=code[i+1:j-1];pos=j
  if not on(m[1]):continue
  if any(on(k) for k in re.findall(r'!on\(([^)]+)\)',m[2])):continue
  key=m[1];ctx={}
  if key in ('COST_PROBE_WAVES','COST_PROBE_BAKED_READS'):ctx['normal']=('vec3<f32>(b0.xy, 1.0), 1.0, ' if key=='COST_PROBE_BAKED_READS' else 'vec3<f32>(0.0, 1.0, 0.0), 1.0, ') if 'jka_normal: vec3<f32>,' in src else ''
  if key=='COST_PROBE_DEFER_BODY':
   a='    // The opaque scene behind this pixel';b='    // Fresnel between the reflected sky';x=src.index(a);y=src.index(b,x);move=src[x:y];src=src[:x]+src[y:];at=src.index('    // How far up a wave this point sits');src=src[:at]+move+src[at:];continue
  src=edits(src,body,ctx)
  for a,b in re.findall(r'\.replace\(\s*('+LIT+r'),\s*('+LIT+r')\)',body):src=src.replace(lit(a),lit(b))
 return src
def wave_stats(src,fold,debug):
 code=fnbody('jka_wave_statistics');a=code.index('let s = if debug {');i=code.index('{',a);j=delim(code,i,'{','}');k=code.index(';',j)+1;src=edits(src,code[:a]);
 if debug:src=edits(src,code[i+1:j-1])
 z=code.index('if !fold_foam',k);src=edits(src,code[k:z]);x=code.index('{',z);y=delim(code,x,'{','}');
 if fold and const_str('WAVE_STATS_SPREAD') in src and const_str('WAVE_STATS_SPREAD_GROUPS') in src:src=edits(src,code[y:])
 return src
def pack_half(src,wide,bits):
 code=fnbody('jka_pack_half_source');i=code.index('let mut late =');src=edits(src,code[:i]);m=re.search(r'String::from\((concat!\()',code[i:]);start=i+m.start(1);end=delim(code,start+len('concat!'));late=rustval(code[start:end],{})
 j=code.index('if wide {',end);k=delim(code,code.index('{',j),'{','}');
 if wide:
  m=re.search(r'late\.push_str\((concat!\()',code[j:k]);start=j+m.start(1);end=delim(code,start+len('concat!'));late+=rustval(code[start:end],{})
 z=code.index('let mut closing',k);src=edits(src,code[k:z],{'late':late});j=code.index('if wide {',z);i=code.index('{',j);k=delim(code,i,'{','}')
 if wide:src=edits(src,code[i+1:k-1]);
 daylight='    let daylight = vec3<f32>(unpack2x16float(jka_pk_d0), jka_d1.x);\n' if wide else '';unpack='    let lace = patterns.pattern.r;' if '    let lace = patterns.pattern.r;' in src else '    let aerated = 0.0;';j=code.index('s = replace_once(&s, unpack_at',k);z=code.index('s = replace_once(&s, "    return vec4<f32>(color, 1.0);"',j)
 src=edits(src,code[j:z],{'unpack_at':unpack,'daylight':daylight});src=replace(src,'    return vec4<f32>(color, 1.0);','    return vec4<f32>(color, 1.0);'+'\n    }'*(2 if wide else 1));
 for m in re.finditer(r's\.push_str\((concat!\()',code[z:]):
  start=z+m.start(1);end=delim(code,start+len('concat!'));v=rustval(code[start:end],{})
  if 'jka_pack_bf16' in v:
   if bits:src=src.replace('unpack2x16float(','jka_unpack_bf16(').replace('pack2x16float(','jka_pack_bf16(')+v
  else:src+=v
 return src
def reduced_glints(src,split):
 code=fnbody('jka_reduced_glints');src=replace(src,entry,entry.replace('-> @location(0) vec4<f32> {','-> JkaReducedOut {'));m=re.search(r's\.push_str\((concat!\()',code);start=m.start(1);end=delim(code,start+len('concat!'));src+=rustval(code[start:end],{});src=src.replace('return vec4<f32>(0.02, 0.08, 0.12, 1.0);','return JkaReducedOut(vec4<f32>(0.02, 0.08, 0.12, 1.0), vec4<f32>(0.0), vec4<f32>(0.0));');
 if not split:return replace(src,'return vec4<f32>(color, 1.0);','return JkaReducedOut(vec4<f32>(color, 1.0), vec4<f32>(0.0), vec4<f32>(0.0));')
 j=code.index('    s = replace_span',end);k=code.index('    // Each statement',j);src=edits(src,code[j:k]);count=0
 def transfer(m):
  nonlocal count
  count+=1;statement=m[2];return m[0]+'\n'+m[1]+statement.replace('above = ','jka_glint_above = ',1).replace('(above,','(jka_glint_above,').replace(', above,',', jka_glint_above,')
 src=re.sub(r'(?m)^([ \t]*)(above = [^;]+;)',transfer,src)
 if count!=5:raise ValueError('glint transfer count '+str(count))
 fog='var color = jka_surface_legacy_fog(apply_fog(above, input.world), input.world);';src=replace(src,fog,fog+'\n    var jka_glint_transfer = jka_surface_legacy_fog(apply_fog(jka_glint_above, input.world), input.world) - color;');j=code.index('    let s = replace_once(&s, "if !front');return edits(src,code[j:])
def native_key(mask=0,mode=0,steps=16,lights=False,near=False,adaptive=False):
 global read
 # Exact source-key behavior: build one variant, not a dynamic material superset.
 defs={'CASCADES':3,'REFLECTION_STEPS':max(4,min(32,steps))};on=lambda k:bool(mask & BITS[k]);fast=on('SURFACE_FAST_HYBRID');scale=2 if mode in (1,3,5) else 4 if mode in (2,4) else 1
 if lights:defs['POINT_LIGHTS']=1
 if fast and on('SURFACE_ADAPTIVE_HYBRID'):defs['JKA_ADAPTIVE_HYBRID']=1
 if fast and not on('COST_PROBE_SSR'):defs['JKA_FAST_SSR']=1
 src=surf_base();probe_only=mask
 if fast:mask &= sum(BITS[k] for k in ('SURFACE_FAST_HYBRID','SURFACE_ADAPTIVE_HYBRID','COST_PROBE_SSR','COST_PROBE_FLOOR'))
 if on('SURFACE_SKIP_FADED_CASCADES'):src=edits(src,fnbody('jka_skip_faded_cascades'))
 if fast:
  i=src.rfind('@fragment',0,src.index(entry));j=src.index('// The motion pass for temporal anti-aliasing',i);src=src[:i]+read(B+'hybrid_fast_surface.wgsl').replace('JKA_FAST_TRANSMISSION',tint)+'\n'+src[j:];src=src.replace('#import naval_ocean::foam::{FOAM_GLOSS,','#import naval_ocean::foam::{FoamPatterns, FOAM_GLOSS,')
 else:src=probe_source(src,mask)
 if on('SURFACE_WAVE_STATISTICS'):src=wave_stats(src,on('SURFACE_WAVE_STATISTICS_FOAM'),on('SURFACE_WAVE_STATISTICS_DEBUG'))
 if any(on(k) for k in ('COST_PROBE_PACK_HALF','COST_PROBE_PACK_HALF_WIDE','COST_PROBE_PACK_BITS')):src=pack_half(src,on('COST_PROBE_PACK_HALF_WIDE'),on('COST_PROBE_PACK_BITS'))
 src=admission(src,on('COST_PROBE_FLOOR'))
 if near:
  a='let wake = wake_surface(xz, input.world, footprint);';src=replace(src,a,'let near_distance = distance(input.world, camera.position.xyz);\n    let near_limit = jka_boundary.scale.w;\n    if near_distance >= near_limit * 1.1 { return vec4<f32>(0.0); }\n    '+a);src=replace(src,'return vec4<f32>(color, 1.0);','return vec4<f32>(color, 1.0 - smoothstep(near_limit * 0.9, near_limit * 1.1, near_distance));')
 if adaptive:
  sky=const_str('SKY_BINDING');src=src.replace(sky,sky+'\n'+const_str('REDUCED_BINDINGS')).replace('@builtin(position) clip: vec4<f32>,','@builtin(position) @invariant clip: vec4<f32>,');a=entry+'\n    if !jka_water_contains(input.grid) { discard; }';src=replace(src,a,a+'\n    if !jka_adaptive_full(vec2<i32>(input.clip.xy)) { discard; return vec4<f32>(0.0); }');src=replace(src,'return vec4<f32>(color, 1.0);','return vec4<f32>(jka_adaptive_tint(color, vec2<i32>(input.clip.xy)), 1.0);');src+='\n'+const_str('ADAPTIVE_WGSL')
 if scale>1:
  src=replace(src,'let pixel = vec2<i32>(input.clip.xy);',f'let pixel = vec2<i32>(input.clip.xy * f32({scale}));');src=reduced_glints(src,probe_only==0);src=footprint(src,scale)
 # Module-level variants are applied to imported sources too. Capture prior readers and restore immediately.
 old_read=read
 def reader(p):
  s=old_read(p)
  if p==V+'noise.wgsl' and probe_only & BITS['COST_PROBE_CHEAP_NOISE']:
   a='fn value_noise(p: vec2<f32>, seed: u32) -> f32 {';i=s.index(a);j=s.index('\n}',i)+2;s=s[:i]+a+'\n    return fract(p.x * 0.618 + p.y * 0.382 + f32(seed) * 0.1);\n}'+s[j:]
  if p==V+'waves.wgsl' and probe_only & BITS['COST_PROBE_SINGLE_WAVE_COPY']:s=replace(s,'    if i >= 2 {','    if true {')
  if p==V+'screen_reflection.wgsl' and probe_only & BITS['COST_PROBE_SERIAL_REFINEMENT']:
   c=fnbody('jka_serial_refinement');m=re.search(r'replace_range\(start\.\.end,\s*(concat!\()',c);i=m.start(1);j=delim(c,i+len('concat!'));s=span(s,'                for (var r = 0; r < REFINEMENTS; r += 2)','                // Accept a surface within',rustval(c[i:j],{}))
  if p in modules.values() and scale>1:s=footprint(s,scale)
  return s
 paths=[V+'surface.wgsl',B+'shader_composer.rs',boundary,B+'surface_refraction.wgsl',B+'surface_fog.wgsl',B+'hybrid_gerstner.wgsl']+crest+([B+'hybrid_fast_surface.wgsl'] if fast else [])
 name=f'native_key_{probe_only:08x}_mode{mode}_steps{defs["REFLECTION_STEPS"]}_lights{int(lights)}_near{int(near)}_adaptive{int(adaptive)}';tail=join(boundary,B+'surface_refraction.wgsl');read=reader
 try:emit(name,src+'\n'+tail,paths,defs,notes='Source-key specialization: cost mask, pixel scale, reflection steps, light and pass selection; no runtime superset branch')
 finally:read=old_read
 return name
# Exercise every named probe, documented combined host test masks, and every pixel-detail mode.
# Combinatorial keys are generated on demand by native_key, not pre-enumerated as billions of files.
maskset={0,*[v for k,v in BITS.items() if k!='COST_PROBE_ALL'],BITS['COST_PROBE_ALL'] & ~BITS['COST_PROBE_FLOOR'],BITS['SURFACE_FAST_HYBRID']|BITS['SURFACE_ADAPTIVE_HYBRID'],BITS['SURFACE_WAVE_STATISTICS']|BITS['SURFACE_WAVE_STATISTICS_FOAM'],BITS['SURFACE_WAVE_STATISTICS']|BITS['SURFACE_WAVE_STATISTICS_DEBUG'],BITS['SURFACE_WAVE_STATISTICS']|BITS['SURFACE_WAVE_STATISTICS_FOAM']|BITS['SURFACE_SKIP_FADED_CASCADES']|BITS['COST_PROBE_FOAM_SPREAD'],BITS['COST_PROBE_PACK_HALF']|BITS['SURFACE_SKIP_FADED_CASCADES'],BITS['COST_PROBE_PACK_BITS']|BITS['COST_PROBE_PACK_HALF_WIDE']}
# Remove bits which are inert on their own according to host contract.
maskset.discard(BITS['SURFACE_WAVE_STATISTICS_FOAM']);maskset.discard(BITS['SURFACE_WAVE_STATISTICS_DEBUG']);
for mask in sorted(maskset):tryrun(f'native_probe_{mask:08x}',lambda mask=mask:native_key(mask))
for mode in range(1,6):
 for mask in (0,BITS['FAR_SHADER_DEFAULT'],BITS['SURFACE_WAVE_STATISTICS']|BITS['SURFACE_WAVE_STATISTICS_FOAM']):tryrun(f'native_mode{mode}_probe{mask:08x}',lambda mode=mode,mask=mask:native_key(mask,mode))
tryrun('native_near',lambda:native_key(near=True));tryrun('native_adaptive_full',lambda:native_key(adaptive=True))
