import pathlib as p,subprocess as sp,sys,re
root=p.Path(__file__).resolve().parent
game=p.Path('C:/Games/JK')
base=root/'base'
cfg=base/'DinurdoJK.cfg'
src=(game/'JKA GameData/base/DinurdoJK.cfg').read_text(errors='ignore')
settings={k.lower():v for k,v in re.findall(r'^seta ((?:r_|cg_fov)\w*) "([^"\r\n;]*)"',src,re.M|re.I)}
settings.update(r_mode='-1',r_customwidth='2560',r_customheight='1440',r_fullscreen='0',com_maxfps='85',r_rainglass='0',r_we='heavyrain',cg_drawgun='0',cg_thirdperson='0',cg_draw2D='0',s_volume='0',s_musicvolume='0',sensitivity='0',con_notifytime='-1')
cfg.write_text(''.join(f'seta {k} "{v}"\n' for k,v in settings.items()))
lines=['team free','noclip','set r_we heavyrain','setviewpos_exact 1376 -6952 187 0 0','perfsample 5 ready','r_pbr','r_dynamicLights','r_fragmentShaderMode']
for m in sys.argv[2]:
 lines+=['set r_rainSurfaceBeads '+m,'r_rainSurfaceBeads','perfsample 2 settle','screenshot_png','perfsample 1 save']
(base/'proof.cfg').write_text('\n'.join(lines+['quit'])+'\n')
with open(root/(sys.argv[1]+'.log'),'w') as log:
 r=sp.run([game/'DinurdoJK.exe','--base',game/'JKA GameData/base','--map','costadelsol','+set','fs_homepath',root,'+exec','proof.cfg'],cwd=game,stdout=log,stderr=sp.STDOUT,timeout=190,creationflags=sp.CREATE_NO_WINDOW)
 print(r.returncode)
