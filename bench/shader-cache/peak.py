"""peak.py SECONDS: peak private memory of DinurdoJK.exe. Matches by name: close your own game first."""
import subprocess,sys,time,ctypes as C,ctypes.wintypes as W
class M(C.Structure): _fields_=[('cb',W.DWORD),('pf',W.DWORD)]+[(x,C.c_size_t) for x in('peakws','ws','a','b','c','d','page','peakpage','priv')]
k=C.WinDLL('kernel32');k.OpenProcess.restype=W.HANDLE;pk=0;end=time.time()+float(sys.argv[1]);p=0;go=False
while time.time()<end:
    if not p:
        o=subprocess.run(['tasklist','/fi','imagename eq DinurdoJK.exe','/fo','csv','/nh'],capture_output=True,text=True).stdout
        if '","' in o: p=int(o.split('","')[1]);h=W.HANDLE(k.OpenProcess(0x1410,False,p))
    else:
        m=M();m.cb=C.sizeof(m)
        if not k.K32GetProcessMemoryInfo(h,C.byref(m),m.cb): break
        pk=max(pk,m.peakpage)
        x=W.DWORD();k.GetExitCodeProcess(h,C.byref(x))
        if x.value!=259: break
    time.sleep(.3)
print('peak private MiB',pk>>20)
