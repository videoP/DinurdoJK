"""size.py CACHE: files, MiB, payloads, cleanup counter"""
import tempfile,pathlib,os
os.chdir(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
import os,struct,sys
c=sys.argv[1];n=b=0;st=[f'cache/{c}'];ref=set();pay={}
while st:
    for e in os.scandir(st.pop()):
        if e.is_dir(): st.append(e.path)
        else:
            z=e.stat().st_size;n+=1;b+=z
            if 'payloads' in e.path: pay[e.name]=z
print(c,n,'files',round(b/2**20),'MiB, payloads',len(pay),'activity MiB',round(struct.unpack('<Q',open(f'cache/{c}/gc.activity','rb').read())[0]/2**20,2))
