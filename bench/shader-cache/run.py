"""Hidden launch with an isolated Vulkan shader cache. Work files go to
%TEMP%/djk-shader-bench (override: DJK_SHADER_BENCH), never to the repo.
The game's logs go to CACHE_DIR/logs; exes from before 2026-12-24 still overwrite the install's.
run.py LABEL CACHE_DIR [--exe X] [--set cvar=val ...] [--env K=V ...] [--timeout S] -- console commands"""
import sys, os, subprocess, threading, time, re, shutil, argparse, pathlib, tempfile
S = pathlib.Path(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
(S/'out').mkdir(parents=True, exist_ok=True)
argv = sys.argv[1:]; cut = argv.index('--'); cmds = argv[cut+1:]
p = argparse.ArgumentParser(); p.add_argument('label'); p.add_argument('cache')
p.add_argument('--exe', default=r'C:\Games\JK\DinurdoJK-Faster.exe'); p.add_argument('--set', action='append', default=[])
p.add_argument('--env', action='append', default=[]); p.add_argument('--timeout', type=float, default=100)
a = p.parse_args(argv[:cut])
cache = S/'cache'/a.cache; cache.mkdir(parents=True, exist_ok=True)
home = S/'home'/a.label; (home/'base').mkdir(parents=True, exist_ok=True)
pinned = S/'pinned.cfg'
if not pinned.exists(): shutil.copy(r'C:\Games\JK\JKA GameData\base\DinurdoJK.cfg', pinned)
sets = {'com_maxfpsUnfocused':'0','r_verbose':'1','r_fullscreen':'0','s_volume':'0'}
sets.update(x.split('=',1) for x in a.set)
lines = [l for l in pinned.read_text(errors='replace').splitlines() if not (len(l.split())>1 and l.split()[1].strip('"').lower() in {k.lower() for k in sets})]
lines += [f'seta {k} "{v}"' for k,v in sets.items()]
(home/'base'/'DinurdoJK.cfg').write_text('\n'.join(lines)+'\n')
env = dict(os.environ, DJK_HEADLESS='1', DINURDOJK_VK_CACHE_TEST_ROOT=str(cache)); env.update(x.split('=',1) for x in a.env)
before = sum(1 for f in cache.rglob('*') if f.is_file())
t0 = time.time()
pr = subprocess.Popen([a.exe,'--base',r'C:\Games\JK\JKA GameData\base','+set','fs_homepath',str(home),'+set','r_pipelineTrace','1',*cmds],
    cwd=r'C:\Games\JK', env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=0x08000000)
log = open(S/'out'/f'{a.label}.log','w',encoding='utf-8')
def pump():
    for raw in pr.stdout:
        log.write(f'{time.time()-t0:8.3f} {raw.decode("utf-8","replace").rstrip()}\n')
th = threading.Thread(target=pump); th.start()
try: code = pr.wait(a.timeout)
except subprocess.TimeoutExpired: pr.kill(); code = 'TIMEOUT'
th.join(5); log.close()
after = sum(1 for f in cache.rglob('*') if f.is_file())
print(f'{a.label}: exit={code} wall={time.time()-t0:.1f}s cache files {before}->{after} pid={pr.pid}')
