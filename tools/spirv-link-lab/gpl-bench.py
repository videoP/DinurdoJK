"""Automated GPL benchmark; defaults to case D cold + warm. No live shader-cache writes.
Each case has an isolated cache. Do not interact with the game during a run.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import zipfile

spec=importlib.util.spec_from_file_location('gpl_report', Path(__file__).with_name('gpl-report.py'))
report=importlib.util.module_from_spec(spec); spec.loader.exec_module(report)
CASES=report.CASES


def write_json(path, value):
    temp=path.with_suffix('.tmp'); temp.write_text(json.dumps(value,indent=2),encoding='utf-8'); temp.replace(path)


def file_digest(path):
    h=hashlib.sha256()
    with path.open('rb') as f:
        for data in iter(lambda: f.read(1024*1024), b''): h.update(data)
    return h.hexdigest()


def wait_gameplay(proc, timeout, meta):
    """Request focus for the launched game at startup only. Reject background samples."""
    import ctypes as ct
    from ctypes import wintypes as wt
    user = ct.WinDLL('user32')
    user.GetForegroundWindow.restype = wt.HWND
    user.GetWindowThreadProcessId.argtypes = [wt.HWND, ct.POINTER(wt.DWORD)]
    user.IsWindowVisible.argtypes = [wt.HWND]
    user.SetForegroundWindow.argtypes = [wt.HWND]
    def owned(hwnd):
        pid = wt.DWORD()
        user.GetWindowThreadProcessId(hwnd, ct.byref(pid))
        return pid.value == proc.pid
    @ct.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def activate(hwnd, _):
        if owned(hwnd) and user.IsWindowVisible(hwnd):
            user.SetForegroundWindow(hwnd)
            return False
        return True
    start = time.monotonic()
    meta['focus_samples'] = meta['background_samples'] = 0
    last_focus = start
    interrupted = False
    requested = False
    while proc.poll() is None:
        elapsed = time.monotonic() - start
        if elapsed > timeout:
            raise subprocess.TimeoutExpired(proc.args, timeout)
        focused = owned(user.GetForegroundWindow())
        if not focused and not requested and elapsed >= 3:
            user.EnumWindows(activate, 0)
            requested = True
        if elapsed >= 5:
            if not meta['focus_samples']:
                print(f'Game foreground after startup: {focused}', flush=True)
            meta['focus_samples'] += 1
            meta['background_samples'] += int(not focused)
            if focused:
                interrupted |= meta['background_samples'] > 0
                last_focus = time.monotonic()
        time.sleep(0.2)
    # The process outlives its window briefly while the renderer shuts down.
    # Allow only a trailing gap, never a focus change inside a sample.
    meta['gameplay_foreground'] = (meta['focus_samples'] > 0 and not interrupted
                                   and time.monotonic() - last_focus < 1.0)
    return proc.returncode


def bundle(root):
    rows=report.collect(root)
    write_json(root/'summary.json',rows)
    # Only benchmark logs and their metadata, never cache data or local cfg.
    target=root/'results.zip'
    with zipfile.ZipFile(target,'w',zipfile.ZIP_DEFLATED) as z:
        z.write(root/'summary.json','summary.json')
        z.write(root/'plan.json','plan.json')
        for case in CASES:
            for phase in ('cold','warm'):
                for suffix in ('.log','.json','.stdout.txt'):
                    p=root/case/(phase+suffix)
                    if p.is_file(): z.write(p,p.relative_to(root))
    print(f'Results: {target}',flush=True)
    return rows


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--exe',type=Path,default=Path(r'C:\Games\JK\DinurdoJK.exe'))
    p.add_argument('--root',required=True,type=Path,help='absolute test directory outside installation and game data')
    p.add_argument('--map',default='mp/ffa3')
    p.add_argument('--no-ocean',action='store_true',help='Set r_ocean 0 for this launch to allow the lean BSP layout')
    p.add_argument('--relight',action=argparse.BooleanOptionalAction,default=None,
                   help='Override map relighting for this launch only')
    p.add_argument('--case',choices=['all',*CASES],default='D')
    p.add_argument('--native-main',action='store_true',
                   help='Include eligible native vs_main/fs_main in GPL (B or D only)')
    p.add_argument('--slang-modules',action=argparse.BooleanOptionalAction,default=True,
                   help='Reuse resident Slang modules for repeated bodies (default on)')
    p.add_argument('--phase',choices=['both','cold','warm'],default='both')
    p.add_argument('--wait-timeout',type=int,default=180,help='seconds per shader readiness wait')
    p.add_argument('--process-timeout',type=int,default=600,help='total seconds per game launch')
    p.add_argument('--no-profile',action='store_true',help='wall timings only; use separate cache root')
    p.add_argument('--gameplay',action='store_true',
                   help='FFA3 fixed-view FPS, PNG and inputdiag in modes 0 and 5. Disables pipeline traces.')
    p.add_argument('--idle-before-switch', type=int, default=0,
                   help='Hold mode 0 for this many seconds to check idle Slang session release')
    a=p.parse_args()
    if a.gameplay:
        if a.map!='mp/ffa3' or a.idle_before_switch:
            p.error('--gameplay requires mp/ffa3 without an idle hold')
        a.no_profile=True
    if a.native_main and a.case not in ('B','D'):
        p.error('--native-main requires case B or D')
    if not re.fullmatch(r'[a-zA-Z0-9_./-]+',a.map) or '..' in a.map or a.map.startswith('/') or a.map.startswith('-'):
        p.error('invalid map name')
    if a.wait_timeout <= 0 or a.process_timeout <= 2*a.wait_timeout:
        p.error('positive wait timeout; process timeout must exceed both waits combined')
    if not a.root.is_absolute(): p.error('--root must be absolute')
    exe=a.exe.resolve(strict=True); root=a.root.resolve()
    if root == exe.parent or root.is_relative_to(exe.parent) or exe.parent.is_relative_to(root):
        p.error('test root must not overlap game installation')
    root.mkdir(parents=True,exist_ok=True)
    digest=file_digest(exe)
    if a.idle_before_switch < 0 or a.process_timeout <= 2*a.wait_timeout + a.idle_before_switch:
        p.error('idle time must be nonnegative and fit within the process timeout')
    hold = ['+perfsample', str(a.idle_before_switch), 'session-idle'] if a.idle_before_switch else []
    def sample(mode):
        if not a.gameplay:
            return []
        label=f'gpl{mode}'
        return ['+setviewpos_exact','712','-1449','-103','90','1',
                '+perfsample','6',label+'settle','+perfsample','6',label+'fps',
                '+screenshot_png','+perfsample','2',label+'photo',
                '+inputdiag',label,'+benchturn','1','1','+perfsample','6.5',label+'input',
                '+benchturn','0']
    commands=['+set','r_backend','vulkan','+set','r_pipelineTrace','0' if a.no_profile else '1',
              *(['+set','com_maxfps','0','+set','r_swapInterval','0','+set','cg_draw2D','0',
                 '+set','r_gpuTimings','0'] if a.gameplay else []),
              *(['+set','r_ocean','0'] if a.no_ocean else []),
              *(['+set','r_relightMap',str(int(a.relight))] if a.relight is not None else []),
              '+set','r_fragmentShaderMode','0','+devmap',a.map,'+waitshadermode','0',str(a.wait_timeout),
              *hold,*sample(0),'+r_fragmentShaderMode','5','+waitshadermode','5',str(a.wait_timeout),
              *sample(5),'+quit']
    cases=list(CASES) if a.case=='all' else [a.case]
    phases=['cold','warm'] if a.phase=='both' else [a.phase]
    # Preflight selected outputs before launching; never overwrite a prior attempt.
    for case in cases:
        for phase in phases:
            log=root/case/(phase+'.log')
            if any(log.with_suffix(s).exists() for s in ('.log','.json','.stdout.txt')):
                p.error(f'{log} or metadata exists; choose a fresh root')
        cache=root/case/'cache'
        if 'cold' in phases and cache.exists() and any(cache.iterdir()): p.error(f'{cache} is not empty')
    plan=root/'plan.json'
    old=[]
    if plan.exists():
        try: old=json.loads(plan.read_text(encoding='utf-8'))['runs']
        except (OSError,ValueError,KeyError,TypeError): p.error('invalid existing plan; choose a fresh root')
    runs=sorted({tuple(x) for x in old} | {(c,p) for c in cases for p in phases})
    write_json(plan,{'runs':runs})
    exit_code=0
    for case in cases:
        gpl,persist=CASES[case]; cache=root/case/'cache'
        for phase in phases:
            if file_digest(exe) != digest:
                print('Game executable changed during the benchmark. Stopping.',file=sys.stderr)
                exit_code=1
                break
            log=root/case/(phase+'.log'); meta_path=log.with_suffix('.json')
            identity={'case':case,'map':a.map,'cache':str(cache),'exe':str(exe),'exe_sha256':digest,'profile':not a.no_profile,'commands':commands,'wait_timeout':a.wait_timeout,'process_timeout':a.process_timeout}
            identity['session_reuse'] = os.environ.get('DINURDOJK_SLANG_SESSION_REUSE') != '0'
            identity['native_main'] = a.native_main
            identity['slang_modules'] = a.slang_modules
            if phase=='warm':
                cold=root/case/'cold.log'; coldmeta=report.read_meta(cold)
                if not cold.is_file() or not coldmeta or not report.summarize(cold,coldmeta)['valid'] or any(coldmeta.get(k)!=v for k,v in identity.items()):
                    print('Warm launch refused: missing/invalid or differently configured cold run.',file=sys.stderr); exit_code=1; break
                if not any((cache/'world_spirv').rglob('*.spv')) or (persist and not any(cache.rglob('*.bin'))):
                    print('Warm launch refused: expected persisted cache files missing.',file=sys.stderr); exit_code=1; break
            cache.mkdir(parents=True,exist_ok=True)
            env=os.environ.copy()
            for k in list(env):
                if k.startswith(('DINURDOJK_VK_GPL_','DINURDOJK_SPIRV_LINK_','DINURDOJK_VK_BINARY_','DINURDOJK_WORLD_FINAL_IDENTITY','DINURDOJK_FRAGMENT_SHARE','DINURDOJK_GPL_BENCH_','DINURDOJK_VK_MONOLITHIC_')) or k in ('DINURDOJK_VK_PIPELINE_CACHE','DINURDOJK_WORLD_MATERIAL_REDUCTION','DINURDOJK_VK_ORDINARY_FINAL_IDENTITY','DINURDO_VK_SHADER_STATS'):
                    env.pop(k,None)
            env.update(DINURDOJK_GPL_BENCH_MAP=a.map,DINURDOJK_VK_GPL=str(int(gpl)),DINURDOJK_VK_DISK_PERSIST=str(int(persist)),DINURDOJK_VK_CACHE_TEST_ROOT=str(cache),JKA_PIPELINE_CACHE_BLOB='0',DINURDOJK_SHADER_PROFILE='0' if a.no_profile else '1',DINURDOJK_VK_GPL_TRACE='0' if a.no_profile else '1',DINURDOJK_VK_BINARY_TRACE='0' if a.no_profile else '1')
            if a.native_main:
                env['DINURDOJK_GPL_BENCH_NATIVE_MAIN']='1'
            env['DINURDOJK_SLANG_MODULES']=str(int(a.slang_modules))
            meta={**identity,'phase':phase,'state':'running','returncode':None}
            write_json(meta_path,meta)
            print(f'CASE {case} {phase}: GPL={int(gpl)} persistence={int(persist)} (automatic)\nLog: {log}',flush=True)
            t=time.monotonic()
            try:
                # Vulkan writes formatted spans to stderr in multiple writes.
                # Independent stdout progress lines can split those records.
                with log.open('xb') as trace, log.with_suffix('.stdout.txt').open('xb') as progress:
                    proc=subprocess.Popen([str(exe),*commands],cwd=exe.parent,env=env,stdout=progress,stderr=trace,stdin=subprocess.DEVNULL)
                    try:
                        meta['returncode']=(wait_gameplay(proc,a.process_timeout,meta) if a.gameplay
                                            else proc.wait(timeout=a.process_timeout))
                        meta['state']='exited'
                    except (subprocess.TimeoutExpired,KeyboardInterrupt) as e:
                        proc.kill(); meta['returncode']=proc.wait(); meta['state']='timeout' if isinstance(e,subprocess.TimeoutExpired) else 'interrupted'
            except OSError as e:
                meta['state']='launch_error'; meta['error']=str(e)
            meta['process_wall_ms']=round((time.monotonic()-t)*1000,3)
            meta['cache_after'] = {}
            for ext in ('spv','bin'):
                sizes = [p.stat().st_size for p in cache.rglob('*.' + ext) if p.is_file()]
                meta['cache_after'][ext] = {'files':len(sizes), 'bytes':sum(sizes)}
            write_json(meta_path,meta)
            if not log.is_file(): log.touch()
            row=report.summarize(log,meta)
            if not row['valid']:
                print('INVALID: '+'; '.join(row['errors']),file=sys.stderr,flush=True); exit_code=1; break
            print('READY: '+json.dumps(row['wall_ms']),flush=True)
        if exit_code: break
    rows=bundle(root)
    return exit_code or (0 if rows and all(r['valid'] for r in rows) else 1)

if __name__=='__main__':
    raise SystemExit(main())
