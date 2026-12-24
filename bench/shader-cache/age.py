"""age.py CACHE HOURS: make every newer entry look last used HOURS ago"""
import tempfile,pathlib,os
os.chdir(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
import os,sys,time
t=time.time()-float(sys.argv[2])*3600; st=['cache/'+sys.argv[1]]; n=0
while st:
    for e in os.scandir(st.pop()):
        if e.is_dir(): st.append(e.path)
        elif e.name.endswith('.bin') and e.stat().st_mtime>t: os.utime(e.path,(t,t)); n+=1
print('aged',n)
