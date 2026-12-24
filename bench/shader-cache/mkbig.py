"""mkbig.py CACHE ACTIVITY_MIB: fill an isolated cache past its 1 GiB cap with 32,000 fake entries"""
import tempfile,pathlib,os
os.chdir(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
import os,sys,struct,time
from concurrent.futures import ThreadPoolExecutor
R=os.path.join('cache',sys.argv[1]); N=32000; BIG=1000
os.makedirs(R+'/payloads',exist_ok=True); old=time.time()-9e5
def one(k):
    d=f'{R}/fs-{k//6:016x}'; os.makedirs(d,exist_ok=True)
    big=k<BIG; ln=1_150_000 if big else 200+k%300; cs=(k+1)*0x9E3779B97F4A7C15 & (2**64-1)
    p=f'{R}/payloads/{cs:016x}-{ln:016x}.bin'
    with open(p,'wb') as f:
        if big: f.truncate(ln+8)      # allocated, never written
        else: f.write(b'x'*(ln+8))
    e=f'{d}/{k:032x}.bin'
    with open(e,'wb') as f: f.write(b'DJKVKREF'+struct.pack('<QQ',cs,ln))
    os.utime(e,(old+k,old+k))
t=time.time()
with ThreadPoolExecutor(8) as x: list(x.map(one,range(N),chunksize=200))
open(R+'/gc.activity','wb').write(struct.pack('<Q',int(float(sys.argv[2])*2**20)))
print(sys.argv[1],'made in',round(time.time()-t,1),'s')
