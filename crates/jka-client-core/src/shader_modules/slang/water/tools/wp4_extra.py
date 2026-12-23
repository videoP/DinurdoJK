# Additional live shader families; called by wp4_compose before inventory write.
import math, ast
C=read(B+'shader_composer.rs')
# Rust literals only (no evaluation of executable Rust).
LIT=r'(?:r#"[\s\S]*?"#|"(?:\\[\s\S]|[^"\\])*")'
def lit(x):
 return x[3:-2] if x.startswith('r#"') else ast.literal_eval(x.replace('\\\n','').replace('\n','\\n'))
def const_str(name):return lit(re.search(r'const '+name+r'\s*:\s*&str\s*=\s*('+LIT+r')\s*;',C)[1])
def hybrid(s):
 p=C[C.index('fn jka_hybrid_surface_source('):C.index('\nfn compose_surface(')]; sky=const_str('SKY_BINDING');s=replace(s,sky,sky+'\n'+join(*crest,B+'hybrid_gerstner.wgsl'))
 for a,b in re.findall(r'replace\(source,\s*('+LIT+r'),\s*('+LIT+r')\)',p):s=replace(s,lit(a),lit(b))
 for a,b in re.findall(r'\.replace\(('+LIT+r'|VERTEX|NORMAL|WINDROWS_END|BUBBLES),\s*('+LIT+r')\)',p):s=replace(s,lit(a) if a.startswith(('"','r#')) else const_str(a),lit(b))
 return s
entry='fn fragment(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {'
far_guard='if (horizon || fan) && camera.curvature > 0.0 {'
# Native RGB default uses exact sRGB decoding in original_surface.rs.
def lin(x):
 v=x/255;return v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4
tint='vec3<f32>('+','.join(str(lin(x)) for x in (0x49,0x57,0x5e))+')'
def footprint(s,scale):
 if scale==1:return s
 def f(n,a):
  if n=='textureSample':return 'textureSampleBias('+','.join(a)+f', {-math.log2(scale):.1f})'
  if n in ('dpdx','dpdy','fwidth'):return f'({1/scale:.2f} * {n}('+','.join(a)+'))'
 return t.rewrite_calls(s,f)
def surf_base():
 s=hybrid(read(V+'surface.wgsl'));p=C[C.index('let far_guard ='):C.index('// Cost probes alone')];consts={k:lit(v) for k,v in re.findall(r'let (\w+) = ('+LIT+r');',p)}
 for a,b in re.findall(r'original\.replace\((\w+),\s*('+LIT+r')\)',p):s=replace(s,consts[a],lit(b))
 deep=consts['deep'];s=replace(s,deep,deep[:-1]+' * (surface.transmission.rgb / '+tint+');')
 u=consts['underside'];m=re.search(r'original\.replace\(underside, &format!\(('+LIT+r')\)\)',p);s=replace(s,u,lit(m[1]).replace('{underside}',u).replace('{{','{').replace('}}','}'))
 return s+'\n'+read(B+'surface_fog.wgsl')
def admission(s,floor=False):
 p=C[C.index('let core = core.replace(\n            "let sun_radiance'):C.index('let core = if near_detail')]
 for a,b in re.findall(r'\.replace\(\s*('+LIT+r'),\s*('+LIT+r'),?\s*\)',p):s=s.replace(lit(a),lit(b))
 a='\n    if !jka_water_contains(input.grid) { discard; }';a+= '\n    return vec4<f32>(0.02, 0.08, 0.12, 1.0);' if floor else ''
 return replace(s,entry,entry+a+'\n    let jka_admission = jka_water_sky_admission(input.grid);')
def native():
 base=surf_base();origins=[V+'surface.wgsl',B+'shader_composer.rs',B+'surface_fog.wgsl',boundary,B+'surface_refraction.wgsl']+crest+[B+'hybrid_gerstner.wgsl']
 # Reflection step values are static template parameters, not uniform flags.
 for lights,material,ssr in itertools.product((False,True),('original','fast','adaptive'),(False,True)):
  if material=='original' and not ssr:continue
  x=base;defs={'CASCADES':3,'REFLECTION_STEPS':16};paths=origins[:]
  if lights:defs['POINT_LIGHTS']=1
  if material!='original':
   i=x.rfind('@fragment',0,x.index(entry));j=x.index('// The motion pass for temporal anti-aliasing',i);fast=read(B+'hybrid_fast_surface.wgsl').replace('JKA_FAST_TRANSMISSION',tint);x=x[:i]+fast+'\n'+x[j:];x=x.replace('#import naval_ocean::foam::{FOAM_GLOSS,','#import naval_ocean::foam::{FoamPatterns, FOAM_GLOSS,');paths+=[B+'hybrid_fast_surface.wgsl'];
   if ssr:defs['JKA_FAST_SSR']=1
   if material=='adaptive':defs['JKA_ADAPTIVE_HYBRID']=1
  x=admission(x);tail=join(boundary,B+'surface_refraction.wgsl');emit(f'native_{material}_lights{int(lights)}_ssr{int(ssr)}',x+'\n'+tail,paths,defs,notes='Live surface splice; reflection steps 16 candidate; other values and probes not exhaustively generated')
 # Wireframe and both reconstruction passes are independent source bodies.
 base=hybrid(read(V+'surface.wgsl')).replace(far_guard,'{');i=base.index('@fragment\n'+entry);k=base.index('{',i);j=close(base,k,'{','}');p=C[C.index('pub fn jka_wireframe_module'):C.index('pub fn jka_near_surface_module')];f=re.search(r'let fragment = r#"(.*?)"#;',p,re.S)[1];emit('native_wireframe',base[:i]+f+base[j:]+'\n'+read(boundary),origins,{'CASCADES':3,'REFLECTION_STEPS':16})
 p=C[C.index('fn jka_reconstruct_from_source'):C.index('#[cfg(test)]',C.index('fn jka_reconstruct_from_source'))];f=re.search(r'let fragment = r#"(.*?)"#;',p,re.S)[1];sky=const_str('SKY_BINDING');x=base.replace(sky,sky+'\n'+const_str('REDUCED_BINDINGS'))
 for adaptive in (False,True):
  y=x;fragment=f;decision=''
  if adaptive:
   y=y.replace('@builtin(position) clip: vec4<f32>,','@builtin(position) @invariant clip: vec4<f32>,');fragment=fragment.replace('    if !jka_water_contains(input.grid) { discard; }\n','    if !jka_water_contains(input.grid) { discard; }\n    if jka_adaptive_full(vec2<i32>(input.clip.xy)) { discard; return vec4<f32>(0.0); }\n');decision=const_str('ADAPTIVE_WGSL')
  i=y.index('@fragment\n'+entry);j=close(y,y.index('{',i),'{','}');emit('native_reconstruct_'+str(int(adaptive)),y[:i]+fragment+y[j:]+'\n'+read(boundary)+'\n'+decision,origins,{'CASCADES':3,'REFLECTION_STEPS':16})
tryrun('native_surface',native)
def ninja_surfaces():
 up=read(V+'surface.wgsl').split('@fragment\nfn fragment(')[0]
 for a,b in re.findall(r'\(('+LIT+r'),\s*('+LIT+r')\)',C[C.index('for (from,to) in [',C.index('fn ninja_surface_module')):C.index('if open_sea {',C.index('fn ninja_surface_module'))]):up=replace(up,lit(a),lit(b))
 for kind,var,ssr in itertools.product(('ocean','coast'),('full','open_sea','clipmap','adaptive','reduced','late_fft'),(False,True)):
  if kind=='ocean' and var!='full':continue
  open_sea=var!='full';src=up;defs={'CASCADES':3,'REFLECTION_STEPS':16};host=[B+'ninja_'+kind+'_surface.wgsl'];mat=[N+'river_material.wgsl',N+kind+'_material.wgsl']+([N+'coast_whitewater_common.wgsl'] if kind=='coast' else []);paths=[boundary,B+'surface_fog.wgsl']+crest+mat+[W+'slw.wgsl'];body=join(*paths)
  if ssr:defs['JKA_NINJA_SSR']=1
  if open_sea:
   defs['JKA_NINJA_OPEN_SEA']=1
   if ssr:defs['JKA_FAST_SSR']=1
   src=src.replace('#import naval_ocean::foam::{FOAM_GLOSS,','#import naval_ocean::foam::{FoamPatterns, FOAM_GLOSS,');f=read(B+'hybrid_fast_surface.wgsl').replace('* (surface.transmission.rgb / JKA_FAST_TRANSMISSION);','* (surface.transmission.rgb / JKA_FAST_TRANSMISSION) * NINJA_COAST_DEEP_TINT;').replace('@fragment\n'+entry,'fn jka_fast_fragment(input: VertexOut, front: bool, ninja_wake_foam: f32) -> vec4<f32> {\n    let jka_admission = jka_water_sky_admission(input.grid);').replace('JKA_FAST_TRANSMISSION',tint).replace('jka_hybrid.breaker.x > 2.5','false').replace('jka_hybrid.breaker.x > 0.5','false');body+='\n'+join(B+'hybrid_gerstner.wgsl',B+'surface_refraction.wgsl')+'\n'+f;paths+=[B+'hybrid_gerstner.wgsl',B+'surface_refraction.wgsl',B+'hybrid_fast_surface.wgsl']
  if var in ('clipmap','adaptive','reduced','late_fft'):defs['JKA_NINJA_'+{'clipmap':'WAVE_CLIPMAP','adaptive':'ADAPTIVE','reduced':'REDUCED','late_fft':'LATE_FFT'}[var]]=True
  if var in ('adaptive','reduced'):src=src.replace('@builtin(position) clip: vec4<f32>,','@builtin(position) @invariant clip: vec4<f32>,')
  if var in ('clipmap','adaptive'):host+=[B+'ninja_coast_'+('wave_clipmap' if var=='clipmap' else 'adaptive')+'.wgsl']
  text=src+'\n'+body+'\n'+join(*host);emit(f'ninja_{kind}_{var}_ssr{int(ssr)}',footprint(text,2 if var=='reduced' else 1),[V+'surface.wgsl',B+'shader_composer.rs']+paths+host,defs,notes='Live Ninja host+private material; reduced import footprint and reflection-step family need further verification',exact=var!='reduced')
tryrun('ninja_surface',ninja_surfaces)
# Constants from the generated secondary shader library (not placeholder LUTs).
def secondary():
 s=read(W+'secondary.rs');consts={}
 for k,v in re.findall(r'pub const (\w+)\s*:\s*[^=]+?=\s*(.*?);',s,re.S):
  try:consts[k]=ast.literal_eval(v)
  except:pass
 def cv(key,typ,vals):return f'const RIVER_SPRAY_{key}: {typ} = '+(f'{typ}('+','.join(map(str,vals))+')' if isinstance(vals,(list,tuple)) else str(vals))+';'
 c=[]
 for k in ('ALPHA','SIZE'):
  vals=consts[k+'_LUT'];c+=[cv(k+'_LUT',f'array<f32,{len(vals)}>',vals),cv(k+'_COUNT','u32',str(len(vals))+'u')]
 for k,x in [('LIFETIME','LIFETIME'),('REFERENCE_FOV',None)]:c+=[cv(k,'f32',consts[x] if x else math.tan(math.radians(consts['MAXIMUM_FOV_DEGREES']*.5)))]
 for k,x,n in [('SIZE_RANGE','SPRITE_SIZE_RANGE',2),('ROTATION_RANGE','SPRITE_ROTATION_RANGE',2),('ROTATION_RATE','ROTATION_RATE_RANGE',2),('NEAR_FAR','NEAR_FAR_MAXIMUM',2),('GRAVITY','GRAVITY',3),('BUOYANCY','BUBBLE_BUOYANCY',3),('SPEED_GATE','RESTRICT_SPEED',2),('BASE_COLOR','BASE_COLOR',3)]:c+=[cv(k,f'vec{n}<f32>',consts[x])]
 for k,x in [('HIDDEN','HIDDEN_VISIBILITY_TAG'),('REJECTION_SAMPLES','REJECTION_SAMPLES'),('SEED_FLOAT','SEED_FLOAT'),('SEED_VECTOR2','SEED_VECTOR2'),('SEED_RECYCLER','SEED_RECYCLER_CALL')]:c+=[cv(k,'i32',consts[x])]
 c+=[cv('CRITERIA','array<vec4<f32>,4>',[f'vec4<f32>({consts[k][0][0]},{consts[k][0][1]},{consts[k][1]},0.0)' for k in ('VORTICITY','VELOCITY','CURVATURE','DEPTH_DIFFERENCE')])]
 for k,keys in [('EMISSION','EMISSION_MULT MAX_EMISSION MIN_EMIT_AMOUNT MIN_WATER_DEPTH'),('SPAWN_VELOCITY','NORMAL_VELOCITY_MAGNITUDE FLUID_VELOCITY_MAGNITUDE VELOCITY_MULT'),('MATERIAL','OPACITY_MULT DISTORTION_STRENGTH DISTORTION_SCALE NOISE_CENTRE'),('MASK','SPHERE_RADIUS SPHERE_HARDNESS NORMAL_SPHERE_RADIUS NORMAL_FLATNESS')]:
  vals=[consts[x] for x in keys.split()];c+=[cv(k,f'vec{len(vals)}<f32>',vals)]
 lib='\n'.join(c)+'\n'+read(W+'secondary_common.wgsl');emit('river_secondary',lib+'\n'+read(W+'secondary.wgsl'),[W+'secondary.rs',W+'secondary_common.wgsl',W+'secondary.wgsl']);return lib
try:
 lib=secondary();settings='''fn river_motion(delta:f32)->RiverMotion {return RiverMotion(vec4<f32>(0.1,0.0,200.0,authored.detail.x),vec4<f32>(1.0,1.0,delta,0.0));}
fn river_wpo_advection()->RiverAdvection {return RiverAdvection(vec4<f32>(20.0,70.0,2.0,0.0005),vec4<f32>(1.0,2.0,0.0,0.0));}
fn river_detail_advection()->RiverAdvection {return RiverAdvection(vec4<f32>(20.0,70.0,2.0,0.0005),vec4<f32>(1.0,0.0,0.0,0.0));}
fn river_foam_advection()->RiverAdvection {return RiverAdvection(vec4<f32>(20.0,70.0,2.0,0.001),vec4<f32>(1.0,0.0,0.0,0.0));}
fn river_wave_height()->RiverWaveHeight {return RiverWaveHeight(vec4<f32>(0.1,0.0,400.0,3.0),vec4<f32>(authored.detail.y,200.0,0.0,0.0));}
fn river_foam_settings()->RiverFoamSettings {return authored.foam;}
fn river_slw_parameters()->RiverSlwParameters {return authored.water;}'''
 p=[W+x+'.wgsl' for x in ('material','wave_advection','wave_vertex','surface','edge','foam','slw')];q=[R+'river_surface.wgsl']+[N+x+'.wgsl' for x in ('river_material','river_material_lw3','river_underwater')]+[R+'river_ssr.wgsl',R+'river_composite.wgsl',B+'underwater_optics.wgsl',R+'river_underwater.wgsl',W+'normal_codec.wgsl',R+'river_far.wgsl'];emit('river_surface_live','#import naval_sky::environment::{SkyEnvironment, env_irradiance, env_radiance}\n'+join(*p)+'\n'+raw(read(R+'river_slw.rs'),'ADAPTER_SHADER')+'\n'+settings+'\n'+join(*q)+'\n'+lib+'\n'+read(R+'river_spray.wgsl'),[R+'river_surface.rs',R+'river_slw.rs',W+'secondary.rs']+p+q+[R+'river_spray.wgsl'],notes='Actual runtime river material and spray library composition; constants extracted from source defaults')
except Exception as e:fail['river_surface_live']=str(e)
# BSP's actual section-expansion and raster-world composition, including provider and stub branches.
def bsp():
 p=J+'bsp.wgsl';s=read(p);paths=[p]
 def section(m):
  f=J+'shader_modules/'+m[1];paths.append(f);text=read(f);r=re.search(r'(?m)^// @djk-section '+re.escape(m[2].strip())+r'\s*\n([\s\S]*?)^// @djk-endsection',text);return r[1]
 s=re.sub(r'(?m)^// @djk-include ([^#\n]+)#([^\n]+)',section,s)
 prefix=[J+x+'.wgsl' for x in ('weather_surface','weather_wake','weather_surface_world','foliage_wind','surface_deformation','vanilla_water_wake')];flags='\n'.join('const '+k+': u32 = '+v+'u;' for k,v in re.findall(r'(?m)^\s*(MATERIAL_\w+)\s*=\s*(0x[\da-fA-F]+|\d+);',read(J+'material_flags.rs')));tail=[J+'sky_fractal.wgsl']+[J+'renderer/lighting/'+x+'.wgsl' for x in ('lightmap_sun','lightmap_local','shadow_coverage')];guard='fn lamp_raster_receiver_culling_safe() -> bool { return true; }'
 for ninja in (False,True):
  f=join(*prefix[4:]);n=[]
  if ninja:
   f=f.replace('fn ninja_snow_vertex_offset(','fn ninja_snow_vertex_offset_stub(').replace('fn ninja_snow_material(','fn ninja_snow_material_stub(');n=[N+'snow_humpy1.wgsl',N+'snow_composite.wgsl',J+'ninja_snow_surface.wgsl'];f+='\n'+join(*n)
  src=s+'\n'+join(J+'shader_modules/weather/column.wgsl',*prefix[:3])+'\n'+flags+'\n'+read(prefix[3])+'\n'+f+'\n'+join(*tail[:2])+'\n'+guard+'\n'+join(*tail[2:]);emit('bsp_water_raster_provider'+str(int(ninja)),src,paths+prefix+n+tail+[J+'shader_modules/weather/column.wgsl',J+'material_flags.rs',J+'renderer/lighting/ray_tracing.rs'],notes='Raster BSP section expansion and world composition; shared WP01 pipeline overrides and RT transformations not ported here',exact=True)
tryrun('bsp',bsp)
for fmt in ('rgba16float','rgba32float'):
 p=W+'water_info.wgsl';emit('river_water_info_'+fmt,read(p).replace('FIELD_FORMAT',fmt),[p,R+'river_water_info.rs'],notes='Native format-specialized storage image')
group('crest_composite',[B+'crest_composite.wgsl'],{'CASCADES':3});group('caustics_receiver',[B+'caustics_receiver.wgsl',boundary],{'CASCADES':3})
def rain_heights():
 p=V+'rain_heights.wgsl';s=read(p);r=read(B+'rain_heights.rs');store=lit(re.search(r'let store = ('+LIT+r');',r)[1]);s=s.replace('centre: vec4<f32>,','centre: vec4<f32>,\n    eye: vec4<f32>,').replace('#import naval_ocean::waves::height_at','#import naval_ocean::waves::height_at\n#import naval::camera::camera').replace(store,'if !jka_water_contains(xz) { return; }\n    let relative_height = height_at(xz) + wake_height(xz) + rain_patch.eye.x - camera.position.y;\n    textureStore(heights_out, vec2<i32>(id.xy), vec4<f32>(relative_height, 0.0, 0.0, 1.0));');emit('rain_heights_live',s+'\n'+read(boundary),[p,boundary,B+'rain_heights.rs'],{'CASCADES':3})
tryrun('rain_heights',rain_heights)
