"""Native Slang structural source generator (offline reference for WP08).
Port of renderer/world/programs.rs::generated_source / specialized_tc_mods.
Feed only the selected effective StageProgram and normalized VertexRecipe from Rust.
The template is already Slang: no WGSL or Naga at generation/compile time.
"""
import argparse, hashlib, json, re
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from shared_sources import read_source
HERE=Path(__file__).resolve().parent

def bounds(s,n):
 for m in re.finditer(r'\b'+re.escape(n)+r'\s*\(',s):
  j=m.end()-1;d=1
  while d:
   j+=1;d+=(s[j]=='(')-(s[j]==')')
  # match definition, not invocation or forward declaration
  k=j+1
  while k<len(s) and s[k].isspace():k+=1
  if s[k:k+1]==':':
   k+=1
   while k<len(s) and (s[k].isspace() or s[k].isalnum() or s[k]=='_'):k+=1
  if s[k:k+1]!='{':continue
  # Require declaration immediately before function name, not if/while.
  if not re.search(r'\b(?:float[234]?|uint|bool|GeneratedVertexOut|VertexOut)\s*$',s[max(0,m.start()-50):m.start()]):continue
  start=k+1;d=1
  while d:k+=1;d+=(s[k]=='{')-(s[k]=='}')
  return start,k
 raise ValueError('function definition not found: '+n)

def body(s,n):a,b=bounds(s,n);return s[a:b]
def replace_body(s,n,r):a,b=bounds(s,n);return s[:a]+r+s[b:]
def block(s,m):
 a=m.end();i=a;d=1
 while d:d+=(s[i]=='{')-(s[i]=='}');i+=1
 return s[a:i-1]

def generate(template,recipe):
 # Recipe shape is a direct serialization of Rust effective v and m after program_key/program_variant.
 v=recipe['variant'];m=recipe['material'];vr=m['vertex_recipe'];p=m['program'];assert p in ('GeneratedBasic','GeneratedEnhanced')
 assert all(k in v and type(v[k])==bool for k in ('legacy_fog','jump_shade','static_bsp_ao','surface_deformation','baked_sun_relight','pbr','deluxe','pbr_vertex_lightgrid'))
 assert len(vr['tc_mods'])==len(vr['stretch_funcs'])==4 and len(vr['wave_funcs'])==2
 assert all(type(k)==int and 0<=k<=6 for k in vr['tc_mods']);assert all(type(k)==int and 0<=k<=5 for k in vr['stretch_funcs']+vr['wave_funcs']);assert 0<=vr['surface_material']<=255
 tc=m['tc_gen'];assert tc in range(4);flags=m['flags'];assert 0<=flags<=0xffffffff
 # Same mask constants as material_flags.rs. Numeric material data stays in buffers.
 RGB_VERTEX=0x1;IMPLICIT_LIGHTMAP=0x2;RGB_ONE_MINUS_VERTEX=0x80000;ALPHA_VERTEX=0x100000;ALPHA_ONE_MINUS_VERTEX=0x200000;RGB_WAVE=0x08000000;ALPHA_WAVE=0x10000000
 enhanced=p=='GeneratedEnhanced';wave=bool(flags&(RGB_WAVE|ALPHA_WAVE));color=bool((flags&(RGB_VERTEX|RGB_ONE_MINUS_VERTEX) and not flags&RGB_WAVE) or (flags&(ALPHA_VERTEX|ALPHA_ONE_MINUS_VERTEX) and not flags&ALPHA_WAVE));lm=enhanced or bool(flags&IMPLICIT_LIGHTMAP);pos=enhanced or v['legacy_fog'] or v['jump_shade'];baked=enhanced and v['baked_sun_relight']
 orig=body(template,'apply_tc_mods');new='\n    var uv = base_uv;\n    let time = shader_stage_time();\n'
 for i,k in enumerate(vr['tc_mods']):
  if not k:continue
  match=re.search(r'if\s*\(\(kind\s*==\s*'+str(k)+r'u\)\)\s*\{',orig);assert match,k
  fixed=block(orig,match).replace('uint(b.y + 0.5)',f'{vr["stretch_funcs"][i]}u');new+=f'    {{\nlet a = material.mods[{2*i}u];\nlet b = material.mods[{2*i+1}u];\n{fixed}\n    }}\n'
 new+='    return uv;\n';s=replace_body(template,'apply_tc_mods',new)
 uvs=['input.uv','input.lightmap_uv','float2(dot(input.position, material.vector_s.xyz), dot(input.position, material.vector_t.xyz))','float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5)']
 env='let n = normalize(input.normal);\nlet view = normalize(camera.camera_pos_time.xyz - input.position);\nlet reflected = reflect(-view, n);\n' if tc==3 else ''
 s=replace_body(s,'generated_uv','\n'+env+f'return apply_tc_mods({uvs[tc]}, input.position);\n')
 s=s.replace('material.wave_funcs.x',f'{vr["wave_funcs"][0]}u').replace('material.wave_funcs.y',f'{vr["wave_funcs"][1]}u')
 # Port the WGSL composer wave replacement to Slang, maintaining the original helper
 # as vertex_wave_gens. Forward declarations are adjusted separately from the definition.
 if wave:
  old=f'wave = rgb_wave_glow({vr["wave_funcs"][0]}u, material.wave_rgb, shader_stage_time());';assert old in s;s=s.replace(old,'wave = generated_wave_color.x;')
  a,b=bounds(s,'apply_wave_gens');j=s.rfind('apply_wave_gens',0,a);s=s[:j]+'vertex_wave_gens'+s[j+len('apply_wave_gens'):]
  # Existing prototype retained for FS wrapper. A prototype for the new VS helper is added.
  idx=s.index('float4 apply_wave_gens(float4 color);');s=s[:idx]+ 'static float4 generated_wave_color = float4(0.0);\nfloat4 vertex_wave_gens(float4 color);\n'+s[idx:]
  s+='\nfloat4 apply_wave_gens(float4 color) {\nvar djk_out = color;\nif ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) { djk_out = float4(generated_wave_color.rgb, djk_out.a); }\nif ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) { djk_out.a = generated_wave_color.a; }\nreturn djk_out;\n}\n'
 fields=[('uv','float2')]
 if lm:fields.append(('lightmap_uv','float2'))
 if color:fields.append(('color','float4'))
 if pos:fields.append(('world_position','float3'))
 if v['static_bsp_ao']:fields.append(('sky_dir_ao','float4'))
 if enhanced:fields.append(('world_normal','float3'))
 if v['surface_deformation']:fields.extend([('shell_kind','uint'),('shell_coverage','float')])
 if baked:fields.append(('baked_sun_fit','float4'))
 if v['pbr'] and v['deluxe'] and v['pbr_vertex_lightgrid']:fields.extend([('pbr_lightgrid_direction','float4'),('pbr_lightgrid_lighting','float4')])
 if wave:fields.append(('wave_color','float4'))
 s+='\nstruct GeneratedVertexOut {\n[[vk::invariant]] precise float4 clip_position : SV_Position;\n'
 for i,(n,t) in enumerate(fields):s+=f'[[vk::location({i})]] '+('nointerpolation ' if t=='uint' or n in ('wave_color','baked_sun_fit') else '')+f'{t} {n} : TEXCOORD{i};\n'
 s+='};\n[shader("vertex")]\nGeneratedVertexOut vs_generated(VertexIn input, '+('[[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, ' if baked else '')+'uint instance_index : SV_InstanceID) {\nGeneratedVertexOut output = (GeneratedVertexOut)0;\n'
 if enhanced:
  surf_id='legacy_dlight_surface_id' if baked else '0xffffffffu';s+=f'let surface = world_vertex(input, instance_index, {surf_id});\noutput.clip_position = surface.clip_position;\n';s+=''.join(f'output.{n} = surface.{n};\n' for n,_ in fields if n!='wave_color')
 else:
  s+='output.clip_position = mul(float4(input.position, 1.0), camera.view_proj);\noutput.uv = generated_uv(input);\n'
  for yes,n,rhs in ((lm,'lightmap_uv','input.lightmap_uv'),(color,'color','input.color'),(pos,'world_position','input.position'),(v['static_bsp_ao'],'sky_dir_ao','float4(float3(0.0), input.static_ao)')):
   if yes:s+=f'output.{n} = {rhs};\n'
 if wave:s+='output.wave_color = vertex_wave_gens(float4(1.0));\n'
 s+='return output;\n}\n[shader("fragment")]\nfloat4 fs_generated(GeneratedVertexOut input) : SV_Target0 {\n'
 if wave:s+='generated_wave_color = input.wave_color;\n'
 if enhanced:
  s+='VertexOut surface = (VertexOut)0;\nsurface.clip_position = input.clip_position;\n';s+=''.join(f'surface.{n} = input.{n};\n' for n,_ in fields if n!='wave_color');s+=body(s,'fs_main_legacy_fog' if v['legacy_fog'] else 'fs_main').replace('input.','surface.').replace('shade_surface(input)','shade_surface(surface)')
 else:
  b=body(s,'fs_world_minimal').replace('input.world_ao.xyz','input.world_position' if pos else 'float3(0.0)').replace('input.world_ao.w','input.sky_dir_ao.w' if v['static_bsp_ao'] else '1.0')
  if not color:b=b.replace('input.color','float4(1.0)')
  if not lm:b=b.replace('input.lightmap_uv','float2(-1.0)')
  s+=b
 s+='\n}\n';return s,{'program':p,'fields':fields,'surface_id':baked,'wave_vertex_only':wave,'shape':recipe,'sha256':hashlib.sha256(s.encode()).hexdigest()}

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('recipe',type=Path);p.add_argument('output',type=Path);p.add_argument('--template',type=Path,default=HERE.parents[6]/'DinurdoJK-ninja/src/slang/bsp/full_lean_private.slang');a=p.parse_args();s,m=generate(read_source(a.template),json.loads(a.recipe.read_text()));a.output.write_text(s);a.output.with_suffix('.recipe.json').write_text(json.dumps(m,indent=2)+'\n')
